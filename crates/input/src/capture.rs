use crate::InputEvent;

#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(not(target_os = "android"))]
pub use desktop::{InputCapture, ShortcutKeys, mouse_button};

pub const WHEEL_PIXELS_PER_NOTCH: f64 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Allowed {
    pub keyboard_mouse: bool,
    pub gamepad_slot: Option<u8>,
}

impl Allowed {
    pub fn label(&self) -> String {
        match (self.keyboard_mouse, self.gamepad_slot) {
            (false, None) => "view only".to_owned(),
            (true, None) => "keyboard and mouse".to_owned(),
            (false, Some(slot)) => format!("gamepad in slot {slot}"),
            (true, Some(slot)) => format!("keyboard and mouse, gamepad in slot {slot}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CaptureMode {
    #[default]
    Desktop,
    Immersive,
}

impl CaptureMode {
    pub const fn label(self) -> &'static str {
        match self {
            CaptureMode::Desktop => "desktop",
            CaptureMode::Immersive => "immersive",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Send(InputEvent),
    Grab(bool),
    ToggleOverlay,
    ToggleChat,
    Quit,
    ToggleMicMute,
    ToggleGameMute,
    TogglePads,
    ToggleVideo,
    PushToTalk(bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl VideoRect {
    pub fn fit(frame: (u32, u32), view: (u32, u32)) -> Self {
        let (fw, fh) = (f64::from(frame.0.max(1)), f64::from(frame.1.max(1)));
        let (tw, th) = (f64::from(view.0.max(1)), f64::from(view.1.max(1)));
        let (width, height) = if tw * fh <= th * fw {
            (tw, fh * tw / fw)
        } else {
            (fw * th / fh, th)
        };
        Self {
            x: (tw - width) / 2.0,
            y: (th - height) / 2.0,
            width,
            height,
        }
    }

    pub fn absolute(&self, x: f64, y: f64) -> InputEvent {
        let norm = |value: f64, origin: f64, size: f64| {
            let fraction = ((value - origin) / size.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            (fraction * 65535.0).round() as u16
        };
        InputEvent::MouseMoveAbsolute {
            x: norm(x, self.x, self.width),
            y: norm(y, self.y, self.height),
        }
    }
}

pub(crate) fn whole(rest: &mut f64, value: f64) -> i32 {
    *rest += value;
    let out = rest.trunc();
    *rest -= out;
    out.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_video_is_letterboxed_by_the_limiting_side() {
        let wide = VideoRect::fit((1920, 1080), (2400, 1080));
        assert_eq!(
            (wide.x, wide.y, wide.width, wide.height),
            (240.0, 0.0, 1920.0, 1080.0)
        );
        let tall = VideoRect::fit((1920, 1080), (1080, 2400));
        assert_eq!((tall.x, tall.width), (0.0, 1080.0));
        assert_eq!(tall.height, 607.5);
        assert_eq!(tall.y, (2400.0 - 607.5) / 2.0);
        let at = |x, y| wide.absolute(x, y);
        assert_eq!(
            at(1200.0, 540.0),
            InputEvent::MouseMoveAbsolute { x: 32768, y: 32768 }
        );
        assert_eq!(
            at(0.0, 2000.0),
            InputEvent::MouseMoveAbsolute { x: 0, y: 65535 }
        );
        assert_eq!(
            at(f64::NAN, 0.0),
            InputEvent::MouseMoveAbsolute { x: 0, y: 0 }
        );
        let empty = VideoRect::fit((0, 0), (0, 0));
        assert_eq!((empty.width, empty.height), (1.0, 1.0));
    }
}
