use super::*;

impl InputCapture {
    pub(super) fn key(
        &mut self,
        physical: PhysicalKey,
        pressed: bool,
        repeat: bool,
    ) -> Vec<Action> {
        if let PhysicalKey::Code(code) = physical {
            match code {
                KeyCode::ControlLeft => self.ctrl[0] = pressed,
                KeyCode::ControlRight => self.ctrl[1] = pressed,
                KeyCode::AltLeft => self.alt[0] = pressed,
                KeyCode::AltRight => self.alt[1] = pressed,
                _ => {}
            }
            if pressed
                && !repeat
                && let Some(actions) = self.shortcut(code)
            {
                return actions;
            }
            if let Some(actions) = self.push_to_talk_key(physical, pressed, repeat) {
                return actions;
            }
            if code == KeyCode::Escape && pressed && !self.allowed.keyboard_mouse {
                return vec![Action::Quit];
            }
        }
        if !self.forwarding() || repeat {
            return Vec::new();
        }
        let Some(code) = evdev_from_physical(physical) else {
            return Vec::new();
        };
        let changed = if pressed {
            self.keys.insert(code)
        } else {
            self.keys.remove(&code)
        };
        if changed {
            vec![Action::Send(InputEvent::Key { code, pressed })]
        } else {
            Vec::new()
        }
    }

    pub(super) fn absolute(&self, x: f64, y: f64) -> Option<InputEvent> {
        let frame = self.frame?;
        Some(VideoRect::fit(frame, self.window).absolute(x, y))
    }

    pub fn on_window_event(&mut self, event: &WindowEvent) -> Vec<Action> {
        match event {
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                if *focused {
                    return Vec::new();
                }
                self.ctrl = [false; 2];
                self.alt = [false; 2];
                self.system_alt = false;
                self.engaged = false;
                let mut out = self.release();
                out.extend(self.stop_talking());
                out.extend(self.ungrab());
                out
            }
            WindowEvent::Resized(size) => {
                self.set_window_size(size.width, size.height);
                Vec::new()
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(
                event.physical_key,
                event.state == ElementState::Pressed,
                event.repeat,
            ),
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = Some((position.x, position.y));
                if !self.forwarding() || self.mode != CaptureMode::Desktop {
                    return Vec::new();
                }
                self.absolute(position.x, position.y)
                    .map(Action::Send)
                    .into_iter()
                    .collect()
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if !self.allowed.keyboard_mouse {
                    return Vec::new();
                }
                let pressed = *state == ElementState::Pressed;
                if !self.engaged {
                    return if pressed { self.engage() } else { Vec::new() };
                }
                if self.mode == CaptureMode::Immersive && !self.grabbed {
                    if pressed {
                        self.grabbed = true;
                        return vec![Action::Grab(true)];
                    }
                    return Vec::new();
                }
                let Some(button) = mouse_button(*button) else {
                    return Vec::new();
                };
                let changed = if pressed {
                    self.buttons.insert(button)
                } else {
                    self.buttons.remove(&button)
                };
                if changed {
                    vec![Action::Send(InputEvent::MouseButton { button, pressed })]
                } else {
                    Vec::new()
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if !self.forwarding() {
                    return Vec::new();
                }
                let (x, y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (
                        f64::from(*x) * f64::from(coroom_proto::input::WHEEL_NOTCH),
                        f64::from(*y) * f64::from(coroom_proto::input::WHEEL_NOTCH),
                    ),
                    MouseScrollDelta::PixelDelta(position) => (
                        position.x / WHEEL_PIXELS_PER_NOTCH
                            * f64::from(coroom_proto::input::WHEEL_NOTCH),
                        position.y / WHEEL_PIXELS_PER_NOTCH
                            * f64::from(coroom_proto::input::WHEEL_NOTCH),
                    ),
                };
                let dx = whole(&mut self.wheel_rest.0, x);
                let dy = whole(&mut self.wheel_rest.1, y);
                if dx == 0 && dy == 0 {
                    Vec::new()
                } else {
                    vec![Action::Send(InputEvent::Wheel { dx, dy })]
                }
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn engage(&mut self) -> Vec<Action> {
        self.engaged = true;
        match self.mode {
            CaptureMode::Desktop => self
                .pointer
                .and_then(|(x, y)| self.absolute(x, y))
                .map(Action::Send)
                .into_iter()
                .collect(),
            CaptureMode::Immersive => {
                self.grabbed = true;
                vec![Action::Grab(true)]
            }
        }
    }

    pub fn on_mouse_motion(&mut self, dx: f64, dy: f64) -> Vec<Action> {
        if !self.allowed.keyboard_mouse
            || self.mode != CaptureMode::Immersive
            || !self.grabbed
            || !self.focused
        {
            return Vec::new();
        }
        let dx = whole(&mut self.motion_rest.0, dx);
        let dy = whole(&mut self.motion_rest.1, dy);
        if dx == 0 && dy == 0 {
            Vec::new()
        } else {
            vec![Action::Send(InputEvent::MouseMove { dx, dy })]
        }
    }
}
