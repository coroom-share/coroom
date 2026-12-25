use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use coroom_session::Session as _;
use coroom_session::account::{self, AccountStorage, ServerOptions};
use coroom_session::audio::AudioFormat;
use coroom_session::capture::{CursorShape, CursorState};
use coroom_session::codec::mediacodec::{AndroidChoice, AndroidDecoderInfo, SurfaceSlot};
use coroom_session::codec::{Codec, DecoderSet, GpuImage};
use coroom_session::input::android::{AndroidMotors, AndroidPads, PadAxes, evdev_from_android};
use coroom_session::input::capture::Allowed;
use coroom_session::input::gamepad::{IDLE_POLL, PadChoice, PadKey, PadLink};
use coroom_session::input::touch::{
    TouchAction, TouchConfig, TouchMapper, TouchMode, TouchPointer,
};
use coroom_session::input::{InputEvent, Rumble};
use coroom_session::latency::{LatencyLedger, LatencySummary, LinkSummary};
use coroom_session::loopback::{CursorSink, DecodedFrame, FrameSink, SinkError};
use coroom_session::remote::{
    AudioControl, GuestAudio, GuestInput, HostPadState, RemoteConfig, RemoteSession, SessionEvent,
    TalkMode, VoiceInput,
};
use coroom_transport::quic::Path;

use crate::events::{self, UiEvent};
use crate::images::Outbox;
use crate::mouse::{self, Mouse};
use crate::sentence::{self, Failure, Sentence};
use coroom_session::remote::audio::AudioIssue;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

const CURSOR_SHAPES: usize = 16;

#[derive(Debug, Clone)]
pub struct JoinRequest {
    pub code: String,
    pub server: Option<String>,
    pub mic: bool,
    pub mic_muted: bool,
    pub game_volume: u32,
}

pub type Emit = Arc<dyn Fn(UiEvent) + Send + Sync>;

pub struct Devices {
    pub pads: Mutex<Vec<(i32, PadKey)>>,
    pub touch_config: Mutex<TouchConfig>,
    pub touch_mode: Mutex<TouchMode>,
    pub view: Mutex<(u32, u32)>,
    pub surface: SurfaceSlot,
    pub decoders: Mutex<Vec<AndroidDecoderInfo>>,
}

impl Default for Devices {
    fn default() -> Self {
        Self {
            pads: Mutex::new(Vec::new()),
            touch_config: Mutex::new(TouchConfig::new(24.0, 100, 400, 300)),
            touch_mode: Mutex::new(TouchMode::Trackpad),
            view: Mutex::new((0, 0)),
            surface: SurfaceSlot::new(),
            decoders: Mutex::new(Vec::new()),
        }
    }
}

pub struct Guest {
    emit: Emit,
    session: Mutex<Option<RemoteSession>>,
    outbox: Mutex<Outbox>,
    input: GuestInput,
    audio: AudioControl,
    mic_open: Mutex<bool>,
    touch: Mutex<TouchMapper>,
    mouse: Mutex<Mouse>,
    pads: Arc<Mutex<AndroidPads>>,
    cursor: Arc<CursorSlot>,
    relayed: AtomicBool,
    video_off: AtomicBool,
    decoders: Vec<AndroidChoice>,
    stop: Arc<AtomicBool>,
    poller: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Guest {}

impl Drop for Guest {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

pub fn pad_list(devices: &Devices) -> serde_json::Value {
    let pads = lock(&devices.pads);
    let mut seen: HashMap<&PadKey, ()> = HashMap::new();
    let list: Vec<_> = pads
        .iter()
        .filter(|(_, key)| seen.insert(key, ()).is_none())
        .map(|(device_id, key)| {
            serde_json::json!({
                "device_id": device_id,
                "name": key.name,
                "vendor": key.vendor,
                "product": key.product,
            })
        })
        .collect();
    serde_json::Value::from(list)
}

mod forward;
mod images;
mod input;
mod mic;
mod session;
mod setup;
mod sinks;
mod view;

use setup::*;
pub use sinks::CursorSlot;
use sinks::*;

#[cfg(test)]
mod tests;
