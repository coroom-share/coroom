use super::*;

pub const KEYS_THRESHOLD: i16 = i16::MAX / 2;

pub struct GamepadToKeys<S> {
    inner: S,
    axis_keys: BTreeMap<(u8, u16), bool>,
    scratch: Vec<InputEvent>,
}

impl<S: InputSink> GamepadToKeys<S> {
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            axis_keys: BTreeMap::new(),
            scratch: Vec::with_capacity(64),
        }
    }

    pub fn key_for_button(button: GamepadButton) -> Option<u16> {
        Some(match button {
            GamepadButton::A => codes::KEY_SPACE,
            GamepadButton::B => codes::KEY_E,
            GamepadButton::X => codes::KEY_R,
            GamepadButton::Y => codes::KEY_F,
            GamepadButton::LeftBumper => codes::KEY_Q,
            GamepadButton::RightBumper => codes::KEY_TAB,
            GamepadButton::Back => codes::KEY_ESC,
            GamepadButton::Start => codes::KEY_ENTER,
            GamepadButton::DPadUp => codes::KEY_UP,
            GamepadButton::DPadDown => codes::KEY_DOWN,
            GamepadButton::DPadLeft => codes::KEY_LEFT,
            GamepadButton::DPadRight => codes::KEY_RIGHT,
            GamepadButton::Guide | GamepadButton::LeftStick | GamepadButton::RightStick => {
                return None;
            }
        })
    }

    pub(super) fn translate(&mut self, event: &InputEvent, out: &mut Vec<InputEvent>) {
        match *event {
            InputEvent::GamepadButton {
                button, pressed, ..
            } => {
                if let Some(code) = Self::key_for_button(button) {
                    out.push(InputEvent::Key { code, pressed });
                }
            }
            InputEvent::GamepadAxis { slot, axis, value } => {
                let pairs: &[(u16, bool)] = match axis {
                    GamepadAxis::LeftX => &[
                        (codes::KEY_D, value > KEYS_THRESHOLD),
                        (codes::KEY_A, value < -KEYS_THRESHOLD),
                    ],
                    GamepadAxis::LeftY => &[
                        (codes::KEY_W, value > KEYS_THRESHOLD),
                        (codes::KEY_S, value < -KEYS_THRESHOLD),
                    ],
                    GamepadAxis::LeftTrigger => &[(codes::KEY_LEFTSHIFT, value > KEYS_THRESHOLD)],
                    GamepadAxis::RightTrigger => &[(codes::KEY_LEFTCTRL, value > KEYS_THRESHOLD)],
                    GamepadAxis::RightX | GamepadAxis::RightY => &[],
                };
                for (code, down) in pairs {
                    let previous = self.axis_keys.insert((slot, *code), *down).unwrap_or(false);
                    if previous != *down {
                        out.push(InputEvent::Key {
                            code: *code,
                            pressed: *down,
                        });
                    }
                }
            }
            InputEvent::GamepadConnected { .. } | InputEvent::GamepadDisconnected { .. } => {}
            _ => out.push(*event),
        }
    }
}

impl<S: InputSink> InputSink for GamepadToKeys<S> {
    fn inject(&mut self, event: &InputEvent, guest: GuestId) -> Result<(), InputError> {
        let mut out = std::mem::take(&mut self.scratch);
        out.clear();
        self.translate(event, &mut out);
        let result = out
            .iter()
            .try_for_each(|event| self.inner.inject(event, guest));
        self.scratch = out;
        result
    }

    fn inject_batch(
        &mut self,
        events: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        let mut out = std::mem::take(&mut self.scratch);
        out.clear();
        for event in events {
            self.translate(event, &mut out);
        }
        let applied = self.inner.inject_batch(&out, guest, errors);
        let failed = out.len() - applied;
        self.scratch = out;
        events.len().saturating_sub(failed)
    }

    fn release_all(&mut self, guest: GuestId) -> Result<(), InputError> {
        self.axis_keys.clear();
        self.inner.release_all(guest)
    }

    fn assign_gamepad(&mut self, _slot: u8) -> Result<(), InputError> {
        Ok(())
    }

    fn release_gamepad(&mut self, slot: u8) -> Result<(), InputError> {
        self.axis_keys.retain(|(s, _), _| *s != slot);
        Ok(())
    }

    fn prepare(&mut self) {
        self.inner.prepare();
    }

    fn replace_eis(&mut self, eis: EisProvider) {
        self.inner.replace_eis(eis);
    }

    fn host_cursor(&mut self, at: Option<(u16, u16)>) {
        self.inner.host_cursor(at);
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.inner.tick(now)
    }

    fn describe(&self) -> String {
        format!("{} with gamepads as keys", self.inner.describe())
    }

    fn connect_raw(&mut self, _slot: u8, _device: &GamepadDevice) -> Result<(), InputError> {
        Err(InputError::Unsupported(
            "the host turns gamepads into keys (--gamepad-to-keys)".to_owned(),
        ))
    }
}
