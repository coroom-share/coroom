use std::collections::BTreeSet;

use coroom_session::input::{InputEvent, MouseButton};
use coroom_transport::proto::input::WHEEL_NOTCH;

pub const BUTTON_PRIMARY: i32 = 1;
pub const BUTTON_SECONDARY: i32 = 2;
pub const BUTTON_TERTIARY: i32 = 4;
pub const BUTTON_BACK: i32 = 8;
pub const BUTTON_FORWARD: i32 = 16;

pub fn button_from_android(button: i32) -> Option<MouseButton> {
    Some(match button {
        BUTTON_PRIMARY => MouseButton::Left,
        BUTTON_SECONDARY => MouseButton::Right,
        BUTTON_TERTIARY => MouseButton::Middle,
        BUTTON_BACK => MouseButton::Back,
        BUTTON_FORWARD => MouseButton::Forward,
        _ => return None,
    })
}

fn whole(rest: &mut f64, value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    *rest += value;
    let out = rest.trunc();
    *rest -= out;
    out.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

#[derive(Debug, Default)]
pub struct Mouse {
    motion_rest: (f64, f64),
    wheel_rest: (f64, f64),
    pressed: BTreeSet<MouseButton>,
}

impl Mouse {
    pub fn motion(&mut self, dx: f32, dy: f32) -> Option<InputEvent> {
        let dx = whole(&mut self.motion_rest.0, f64::from(dx));
        let dy = whole(&mut self.motion_rest.1, f64::from(dy));
        (dx != 0 || dy != 0).then_some(InputEvent::MouseMove { dx, dy })
    }

    pub fn button(&mut self, button: i32, down: bool) -> (bool, Option<InputEvent>) {
        let Some(button) = button_from_android(button) else {
            return (false, None);
        };
        let changed = if down {
            self.pressed.insert(button)
        } else {
            self.pressed.remove(&button)
        };
        (
            true,
            changed.then_some(InputEvent::MouseButton {
                button,
                pressed: down,
            }),
        )
    }

    pub fn wheel(&mut self, horizontal: f32, vertical: f32) -> Option<InputEvent> {
        let notch = f64::from(WHEEL_NOTCH);
        let dx = whole(&mut self.wheel_rest.0, f64::from(horizontal) * notch);
        let dy = whole(&mut self.wheel_rest.1, f64::from(vertical) * notch);
        (dx != 0 || dy != 0).then_some(InputEvent::Wheel { dx, dy })
    }

    pub fn release(&mut self) -> Vec<InputEvent> {
        self.motion_rest = (0.0, 0.0);
        self.wheel_rest = (0.0, 0.0);
        std::mem::take(&mut self.pressed)
            .into_iter()
            .map(|button| InputEvent::MouseButton {
                button,
                pressed: false,
            })
            .collect()
    }
}

pub fn text_events(text: &str) -> impl Iterator<Item = InputEvent> + '_ {
    text.chars()
        .filter(|ch| !ch.is_control())
        .map(|ch| InputEvent::Text { ch })
}

#[cfg(test)]
mod tests;
