use super::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchConfig {
    pub touch_slop: f32,
    pub tap_timeout_ms: u64,
    pub long_press_timeout_ms: u64,
    pub double_tap_timeout_ms: u64,
    pub sensitivity: f64,
}

impl TouchConfig {
    pub fn new(
        touch_slop: f32,
        tap_timeout_ms: u64,
        long_press_timeout_ms: u64,
        double_tap_timeout_ms: u64,
    ) -> Self {
        Self {
            touch_slop,
            tap_timeout_ms,
            long_press_timeout_ms,
            double_tap_timeout_ms,
            sensitivity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TouchMode {
    #[default]
    Trackpad,
    Direct,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchPointer {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchAction {
    Down,
    PointerDown(i32),
    Move,
    PointerUp(i32),
    Up,
    Cancel,
}

impl TouchAction {
    pub fn from_android(action_masked: i32, action_pointer_id: i32) -> Option<Self> {
        Some(match action_masked {
            motion_event::ACTION_DOWN => TouchAction::Down,
            motion_event::ACTION_UP => TouchAction::Up,
            motion_event::ACTION_MOVE => TouchAction::Move,
            motion_event::ACTION_CANCEL => TouchAction::Cancel,
            motion_event::ACTION_POINTER_DOWN => TouchAction::PointerDown(action_pointer_id),
            motion_event::ACTION_POINTER_UP => TouchAction::PointerUp(action_pointer_id),
            _ => return None,
        })
    }
}
