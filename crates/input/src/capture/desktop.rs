use std::collections::BTreeSet;

use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::{Action, Allowed, CaptureMode, VideoRect, WHEEL_PIXELS_PER_NOTCH, whole};
use crate::keymap::evdev_from_physical;
use crate::{InputEvent, MouseButton};

#[cfg(test)]
mod tests;

mod controls;
mod events;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShortcutKeys {
    pub immersive: KeyCode,
    pub overlay: KeyCode,
    pub chat: KeyCode,
    pub quit: KeyCode,
    pub mic: KeyCode,
    pub game: KeyCode,
    pub pads: KeyCode,
    pub release: KeyCode,
    pub video: KeyCode,
}

impl Default for ShortcutKeys {
    fn default() -> Self {
        Self {
            immersive: KeyCode::KeyG,
            overlay: KeyCode::KeyS,
            chat: KeyCode::KeyC,
            quit: KeyCode::KeyQ,
            mic: KeyCode::KeyM,
            game: KeyCode::KeyV,
            pads: KeyCode::KeyJ,
            release: KeyCode::KeyR,
            video: KeyCode::KeyI,
        }
    }
}

#[derive(Debug, Default)]
pub struct InputCapture {
    mode: CaptureMode,
    allowed: Allowed,
    grabbed: bool,
    engaged: bool,
    focused: bool,
    ctrl: [bool; 2],
    alt: [bool; 2],
    system_alt: bool,
    keys: BTreeSet<u16>,
    buttons: BTreeSet<MouseButton>,
    frame: Option<(u32, u32)>,
    window: (u32, u32),
    pointer: Option<(f64, f64)>,
    motion_rest: (f64, f64),
    wheel_rest: (f64, f64),
    push_to_talk: Option<KeyCode>,
    talking: bool,
    in_front: bool,
    shortcuts: ShortcutKeys,
}

pub fn mouse_button(button: winit::event::MouseButton) -> Option<MouseButton> {
    Some(match button {
        winit::event::MouseButton::Left => MouseButton::Left,
        winit::event::MouseButton::Right => MouseButton::Right,
        winit::event::MouseButton::Middle => MouseButton::Middle,
        winit::event::MouseButton::Back => MouseButton::Back,
        winit::event::MouseButton::Forward => MouseButton::Forward,
        winit::event::MouseButton::Other(_) => return None,
    })
}

impl InputCapture {
    pub fn new() -> Self {
        Self {
            focused: true,
            ..Self::default()
        }
    }

    pub fn mode(&self) -> CaptureMode {
        self.mode
    }

    pub fn grabbed(&self) -> bool {
        self.grabbed
    }

    pub fn forwarding(&self) -> bool {
        self.allowed.keyboard_mouse && self.engaged
    }

    pub fn allowed(&self) -> Allowed {
        self.allowed
    }

    pub fn status_label(&self) -> String {
        if self.allowed.keyboard_mouse {
            format!("{} \u{b7} {} mode", self.allowed.label(), self.mode.label())
        } else {
            self.allowed.label()
        }
    }

    pub fn set_host_frame(&mut self, width: u32, height: u32) {
        self.frame = Some((width, height));
    }

    pub fn set_window_size(&mut self, width: u32, height: u32) {
        self.window = (width, height);
    }

    pub fn set_allowed(&mut self, allowed: Allowed) -> Vec<Action> {
        let mut out = Vec::new();
        if self.allowed.keyboard_mouse && !allowed.keyboard_mouse {
            out.extend(self.release());
            out.extend(self.ungrab());
        }
        if self.allowed.keyboard_mouse != allowed.keyboard_mouse {
            self.engaged = false;
        }
        self.allowed = allowed;
        out
    }

    pub fn release_forwarding(&mut self) -> Vec<Action> {
        if !self.engaged {
            return Vec::new();
        }
        self.engaged = false;
        let mut out = self.release();
        out.extend(self.ungrab());
        out
    }

    pub fn release_held(&mut self) -> Vec<Action> {
        let mut out = self.release();
        out.extend(self.stop_talking());
        out.extend(self.ungrab());
        out
    }

    pub fn set_in_front(&mut self, in_front: bool) -> Vec<Action> {
        let covered = self.in_front && !in_front;
        self.in_front = in_front;
        if covered {
            self.release_held()
        } else {
            Vec::new()
        }
    }

    fn stop_talking(&mut self) -> Option<Action> {
        self.talking.then(|| {
            self.talking = false;
            Action::PushToTalk(false)
        })
    }

    fn ungrab(&mut self) -> Option<Action> {
        self.grabbed.then(|| {
            self.grabbed = false;
            Action::Grab(false)
        })
    }
}
