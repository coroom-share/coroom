use super::*;

impl Ready {
    pub(crate) fn window_state(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: &WindowEvent,
    ) -> bool {
        match event {
            WindowEvent::RedrawRequested => {
                self.redraw(event_loop);
                return true;
            }
            WindowEvent::CloseRequested => {
                if (self.app.host.is_open() && !self.app.probe) || self.app.in_room_as_guest() {
                    self.dispatch(Message::Shortcut(Shortcut::Quit));
                } else {
                    self.save_settings_now();
                    event_loop.exit();
                }
                return true;
            }
            WindowEvent::Resized(size) => {
                self.resized = true;
                let left = self.video_left().round() as u32;
                if let Some(input) = self.input.as_mut() {
                    input
                        .capture
                        .set_window_size(size.width.saturating_sub(left), size.height);
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.resized = true;
                self.reread_monitor();
            }
            WindowEvent::Moved(_) => self.reread_monitor(),
            WindowEvent::MouseInput { state, .. } => self.pressed(state.is_pressed()),
            WindowEvent::Focused(focused) => {
                self.pressed(false);
                if let Some(gamepads) = self.input.as_ref().and_then(|i| i.gamepads.as_ref()) {
                    gamepads.set_focused(*focused);
                }
                self.dispatch(Message::WindowFocused(*focused));
                if *focused && system::reread_on_focus() {
                    self.reread_appearance(self.window.theme());
                }
            }
            WindowEvent::Occluded(hidden) => self.dispatch(Message::WindowOccluded(*hidden)),
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                if let Some(input) = self.input.as_mut() {
                    input
                        .capture
                        .set_modifiers(self.modifiers.control_key(), self.modifiers.alt_key());
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = mouse::Cursor::Available(conversion::cursor_position(
                    *position,
                    self.viewport.scale_factor(),
                ));
                if !self
                    .input
                    .as_ref()
                    .is_some_and(|input| input.capture.grabbed())
                {
                    self.app.now = Instant::now();
                    let effects = self.app.update(Message::PointerMoved);
                    self.run_effects(effects);
                }
            }
            WindowEvent::CursorLeft { .. } => self.cursor = mouse::Cursor::Unavailable,
            WindowEvent::ThemeChanged(theme) => self.reread_appearance(Some(*theme)),
            _ => {}
        }
        false
    }

    fn pressed(&mut self, pressing: bool) {
        self.pressing = pressing;
        if !pressing && self.app.chat.composing {
            self.window.request_redraw();
        }
    }

    pub(crate) fn capture_key(&mut self, event: &WindowEvent) -> bool {
        if let WindowEvent::KeyboardInput { event: key, .. } = event
            && self.app.settings_page.capturing.is_some()
            && key.state == ElementState::Pressed
            && let PhysicalKey::Code(code) = key.physical_key
            && !is_modifier(code)
        {
            let msg = if code == KeyCode::Escape {
                settings_screen::Msg::CancelCapture
            } else {
                settings_screen::Msg::KeyCaptured(key_name(code))
            };
            self.dispatch(Message::Settings(msg));
            return true;
        }
        false
    }

    pub(crate) fn bar_visible(&self) -> bool {
        self.app
            .guest
            .as_ref()
            .is_some_and(|guest| guest.bar_visible(self.app.now))
    }

    pub(crate) fn pointer_over_ui(&self) -> bool {
        if self.interaction != mouse::Interaction::None {
            return true;
        }
        let Some(position) = self.cursor.position() else {
            return false;
        };
        guest::pointer_over_ui(&self.app, position, self.viewport.logical_size())
    }
}
