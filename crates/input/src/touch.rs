use std::collections::BTreeMap;

use coroom_proto::input::WHEEL_NOTCH;

use crate::capture::{VideoRect, WHEEL_PIXELS_PER_NOTCH, whole};
use crate::{InputEvent, MouseButton};

#[cfg(test)]
mod tests;

mod decide;
mod motion;
mod touches;
mod types;
use decide::*;
pub use types::{TouchAction, TouchConfig, TouchMode, TouchPointer};

pub mod motion_event {
    pub const ACTION_DOWN: i32 = 0;
    pub const ACTION_UP: i32 = 1;
    pub const ACTION_MOVE: i32 = 2;
    pub const ACTION_CANCEL: i32 = 3;
    pub const ACTION_POINTER_DOWN: i32 = 5;
    pub const ACTION_POINTER_UP: i32 = 6;
}

#[derive(Debug, Clone, Copy)]
struct Finger {
    start: (f64, f64),
    at: (f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Gesture {
    Idle,
    Pending {
        id: i32,
        start_ms: u64,
        after_tap: bool,
    },
    Moving {
        id: i32,
        last: (f64, f64),
        held: bool,
    },
    TwoPending {
        start: (f64, f64),
        start_ms: u64,
    },
    Scrolling {
        last: (f64, f64),
    },
    Done,
}

#[derive(Debug)]
pub struct TouchMapper {
    config: TouchConfig,
    mode: TouchMode,
    view: (u32, u32),
    frame: Option<(u32, u32)>,
    video: Option<VideoRect>,
    fingers: BTreeMap<i32, Finger>,
    gesture: Gesture,
    last_tap_ms: Option<u64>,
    left: bool,
    motion_rest: (f64, f64),
    wheel_rest: (f64, f64),
}

impl TouchMapper {
    pub fn new(config: TouchConfig) -> Self {
        Self {
            config,
            mode: TouchMode::default(),
            view: (0, 0),
            frame: None,
            video: None,
            fingers: BTreeMap::new(),
            gesture: Gesture::Idle,
            last_tap_ms: None,
            left: false,
            motion_rest: (0.0, 0.0),
            wheel_rest: (0.0, 0.0),
        }
    }

    pub fn set_config(&mut self, config: TouchConfig) {
        self.config = config;
    }

    pub fn config(&self) -> TouchConfig {
        self.config
    }

    pub fn mode(&self) -> TouchMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: TouchMode) -> Vec<InputEvent> {
        if mode == self.mode {
            return Vec::new();
        }
        let out = self.reset();
        self.mode = mode;
        out
    }

    pub fn set_view(&mut self, width: u32, height: u32) {
        self.view = (width, height);
    }

    pub fn set_host_frame(&mut self, width: u32, height: u32) {
        self.frame = Some((width, height));
    }

    pub fn set_video_rect(&mut self, rect: Option<VideoRect>) {
        self.video = rect.filter(|rect| rect.width > 0.0 && rect.height > 0.0);
    }

    pub fn video_rect(&self) -> Option<VideoRect> {
        self.video.or_else(|| {
            let frame = self.frame?;
            (self.view.0 > 0 && self.view.1 > 0).then(|| VideoRect::fit(frame, self.view))
        })
    }

    fn host_scale(&self) -> f64 {
        match (self.video_rect(), self.frame) {
            (Some(rect), Some((width, _))) => f64::from(width.max(1)) / rect.width,
            _ => 1.0,
        }
    }

    pub fn reset(&mut self) -> Vec<InputEvent> {
        let mut out = Vec::new();
        self.abort(&mut out);
        out
    }

    pub fn next_deadline(&self) -> Option<u64> {
        let Gesture::Pending {
            start_ms,
            after_tap,
            ..
        } = self.gesture
        else {
            return None;
        };
        match self.mode {
            TouchMode::Trackpad if after_tap => {
                Some(start_ms.saturating_add(self.config.tap_timeout_ms))
            }
            TouchMode::Trackpad => None,
            TouchMode::Direct => Some(start_ms.saturating_add(self.config.long_press_timeout_ms)),
        }
    }

    pub fn tick(&mut self, time_ms: u64) -> Vec<InputEvent> {
        let mut out = Vec::new();
        self.expire(time_ms, &mut out);
        out
    }
}
