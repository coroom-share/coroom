use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use coroom_proto::input::{GamepadDevice, GamepadTransport, PadData, PadNote};
use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs, GilrsBuilder};
use tracing::{debug, info, warn};

use super::{
    Assessed, AxisFilter, ConnectedPad, DECLARE_RETRY, HidController, IDLE_POLL, Motors, Origin,
    PERIOD, PadChoice, PadKey, PadKind, PadLink, PadLooks, PadOutputs, PadRumble, SeenPad,
    SeenState, assess, pick_or_ask, stick_value, trigger_value,
};
#[cfg(target_os = "linux")]
use super::{EvdevMotors, evdev_motors};
use crate::{GamepadAxis, GamepadButton, GamepadKind, InputError, InputEvent, Rumble};

#[cfg(test)]
mod tests;

mod announce;
mod direct;
mod events;
mod hotplug;
mod map;
mod worker;
pub use map::{MAPPINGS, RESEND, axis, button};
use worker::{Worker, run};

mod declare;
mod motors;
mod raw;
#[cfg(any(
    all(target_os = "linux", feature = "linux-portal"),
    target_os = "windows"
))]
mod raw_loop;
mod state;
#[cfg(any(target_os = "windows", test))]
mod xinput_map;
#[cfg(target_os = "windows")]
mod xinput_poll;
use declare::*;
use motors::*;
pub use motors::{GILRS_FORCE_FEEDBACK, GilrsMotors};
use raw::*;
#[cfg(any(
    all(target_os = "linux", feature = "linux-portal"),
    target_os = "windows"
))]
use raw_loop::*;
use state::*;
#[cfg(any(target_os = "windows", test))]
use xinput_map::*;
#[cfg(target_os = "windows")]
use xinput_poll::*;

pub struct GamepadCapture {
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<SeenPad>>>,
    focused: Arc<AtomicBool>,
    rescan: Arc<AtomicU64>,
    slot: Arc<AtomicU8>,
    paused: Arc<AtomicBool>,
    choice: Arc<Mutex<PadChoice>>,
    generation: Arc<AtomicU64>,
    pads: Arc<Mutex<Vec<ConnectedPad>>>,
    error: Arc<Mutex<Option<String>>>,
    pressed: Arc<Mutex<(u64, Option<PadKey>)>>,
    thread: Option<JoinHandle<()>>,
}

impl GamepadCapture {
    pub fn spawn(link: Arc<dyn PadLink>, choice: PadChoice) -> Result<Self, InputError> {
        let stop = Arc::new(AtomicBool::new(false));
        let slot = Arc::new(AtomicU8::new(0));
        let paused = Arc::new(AtomicBool::new(false));
        let choice = Arc::new(Mutex::new(choice));
        let generation = Arc::new(AtomicU64::new(0));
        let pads = Arc::new(Mutex::new(Vec::new()));
        let error = Arc::new(Mutex::new(None));
        let pressed = Arc::new(Mutex::new((0, None)));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let focused = Arc::new(AtomicBool::new(true));
        let rescan = Arc::new(AtomicU64::new(0));
        let thread = {
            let shared = Shared {
                error: Arc::clone(&error),
                pressed: Arc::clone(&pressed),
                seen: Arc::clone(&seen),
                focused: Arc::clone(&focused),
                rescan: Arc::clone(&rescan),
                stop: Arc::clone(&stop),
                slot: Arc::clone(&slot),
                paused: Arc::clone(&paused),
                choice: Arc::clone(&choice),
                generation: Arc::clone(&generation),
                pads: Arc::clone(&pads),
                link,
            };
            thread::Builder::new()
                .name("gamepads".into())
                .spawn(move || run(&shared))
                .map_err(|err| InputError::Backend(format!("gamepad thread: {err}")))?
        };
        Ok(Self {
            stop,
            slot,
            paused,
            choice,
            generation,
            pads,
            error,
            pressed,
            seen,
            focused,
            rescan,
            thread: Some(thread),
        })
    }

    pub fn pressed(&self) -> (u64, Option<PadKey>) {
        self.pressed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn error(&self) -> Option<String> {
        self.error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_slot(&self, slot: Option<u8>) {
        self.slot.store(slot.unwrap_or(0), Ordering::Release);
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    pub fn set_choice(&self, choice: PadChoice) {
        *self.choice.lock().unwrap_or_else(PoisonError::into_inner) = choice;
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub fn seen(&self) -> Vec<SeenPad> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_focused(&self, focused: bool) {
        self.focused.store(focused, Ordering::Release);
    }

    pub fn rescan(&self) {
        self.rescan.fetch_add(1, Ordering::AcqRel);
    }

    pub fn pads(&self) -> Vec<ConnectedPad> {
        self.pads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Drop for GamepadCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Shared {
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<SeenPad>>>,
    focused: Arc<AtomicBool>,
    rescan: Arc<AtomicU64>,
    slot: Arc<AtomicU8>,
    paused: Arc<AtomicBool>,
    choice: Arc<Mutex<PadChoice>>,
    generation: Arc<AtomicU64>,
    pads: Arc<Mutex<Vec<ConnectedPad>>>,
    error: Arc<Mutex<Option<String>>>,
    pressed: Arc<Mutex<(u64, Option<PadKey>)>>,
    link: Arc<dyn PadLink>,
}
