use super::*;

impl Ready {
    pub(crate) fn window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        let bar_was_visible = self.bar_visible();
        if self.window_state(event_loop, &event) || self.capture_key(&event) {
            return;
        }

        let in_front = self.video_in_front();
        let typing = in_front && self.app.chat.composing;
        let grabbed = self
            .input
            .as_ref()
            .is_some_and(|input| input.capture.grabbed());
        let forwarding = self
            .input
            .as_ref()
            .is_some_and(|input| input.capture.forwarding());
        let mut to_interface = true;
        let mut capture_now = false;
        let mut capture_if_ignored = false;
        match &event {
            WindowEvent::KeyboardInput { event: key, .. } => {
                let code = match key.physical_key {
                    PhysicalKey::Code(code) => Some(code),
                    PhysicalKey::Unidentified(_) => None,
                };
                let pressed = key.state == ElementState::Pressed;
                if in_front && !typing {
                    to_interface = false;
                    if code == Some(KeyCode::F11) {
                        if pressed && !key.repeat {
                            self.shortcut(KeyCode::F11);
                        }
                    } else if code == Some(KeyCode::Escape) && !forwarding {
                        if pressed && !key.repeat {
                            self.shortcut(KeyCode::Escape);
                        }
                    } else if !forwarding && code.is_some_and(|code| self.rail_shortcut(code)) {
                        if pressed
                            && !key.repeat
                            && let Some(code) = code
                        {
                            self.shortcut(code);
                        }
                    } else {
                        capture_now = true;
                    }
                } else if self.talks_with_video_off()
                    && let Some(actions) = self.input.as_mut().and_then(|input| {
                        input
                            .capture
                            .push_to_talk_key(key.physical_key, pressed, key.repeat)
                    })
                {
                    self.apply(actions);
                    return;
                } else if pressed
                    && !key.repeat
                    && let Some(code) = code
                    && self.shortcut(code)
                {
                    return;
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: winit::event::MouseButton::Back,
                ..
            } if !in_front => {
                self.dispatch(Message::Shortcut(Shortcut::Back));
                return;
            }
            WindowEvent::CursorMoved { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. } => {
                if in_front && grabbed {
                    to_interface = false;
                    capture_now = true;
                } else if in_front && !self.over_rail() {
                    capture_if_ignored = true;
                }
            }
            WindowEvent::Focused(_) | WindowEvent::Resized(_) => {
                capture_now = self.input.is_some();
            }
            _ => {}
        }
        let video_event = self.on_video(&event);
        if capture_now && let Some(input) = self.input.as_mut() {
            let actions = input.capture.on_window_event(&video_event);
            self.apply(actions);
        }
        if !to_interface {
            return;
        }
        let converted = conversion::window_event(
            event.clone(),
            self.window.scale_factor() as f32,
            self.modifiers,
        );
        let Some(converted) = converted else {
            return;
        };
        match &event {
            WindowEvent::CursorMoved { .. } if capture_if_ignored => {
                if let Some(input) = self.input.as_mut() {
                    let actions = input.capture.on_window_event(&video_event);
                    self.apply(actions);
                }
                self.queue(converted);
                if !bar_was_visible || self.pointer_over_ui() {
                    self.window.request_redraw();
                }
            }
            WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }
                if capture_if_ignored =>
            {
                let captured = self.process_now(converted);
                if !captured && let Some(input) = self.input.as_mut() {
                    let actions = input.capture.on_window_event(&video_event);
                    self.apply(actions);
                }
            }
            _ => {
                self.queue(converted);
                self.window.request_redraw();
            }
        }
    }
}
