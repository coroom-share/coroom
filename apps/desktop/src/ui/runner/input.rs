use super::*;

impl Ready {
    pub(crate) fn attach_input(&mut self) {
        let Some(controls) = self.backend.guest_controls() else {
            return;
        };
        let size = self.window.inner_size();
        let mut capture = InputCapture::new();
        capture.set_window_size(size.width, size.height);
        capture.set_shortcuts(shortcut_keys(&self.app.settings.input.shortcuts));
        if let Some(name) = &controls.push_to_talk {
            capture.set_push_to_talk(keycode_from_name(name));
        }
        let link: Arc<dyn PadLink> = Arc::new(controls.input.clone());
        let (gamepads, pads_error) =
            match GamepadCapture::spawn(link, self.app.settings.input.pad.clone()) {
                Ok(gamepads) => (Some(gamepads), None),
                Err(err) => (None, Some(err.to_string())),
            };
        self.input = Some(WindowInput {
            controls,
            capture,
            gamepads,
            pads_error,
            pads: None,
            confined: false,
            mode: CaptureMode::Desktop,
            forwarding: false,
        });
    }

    pub(crate) fn detach_input(&mut self) {
        if let Some(mut input) = self.input.take() {
            input.gamepads.take();
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            self.window.set_cursor_visible(true);
            self.pointer_hidden = false;
        }
    }

    pub(crate) fn apply(&mut self, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::Send(event) => {
                    if let Some(input) = &self.input {
                        input.controls.input.send(event);
                    }
                }
                Action::Grab(grab) => self.grab(grab),
                Action::ToggleOverlay => {
                    self.dispatch(Message::Guest(guest::Msg::ToggleStats));
                }
                Action::TogglePads => {
                    self.dispatch(Message::Guest(guest::Msg::TogglePeople));
                }
                Action::ToggleVideo => {
                    self.dispatch(Message::Guest(guest::Msg::ToggleVideo));
                }
                Action::ToggleChat => {
                    self.dispatch(Message::Chat(crate::ui::screens::chat::Msg::Toggle));
                }
                Action::Quit => {
                    let effects = guest::leave(&mut self.app);
                    self.run_effects(effects);
                }
                Action::ToggleMicMute => {
                    if let Some(input) = &self.input {
                        input.controls.audio.toggle_mic();
                    }
                }
                Action::ToggleGameMute => {
                    if let Some(input) = &self.input {
                        input.controls.audio.toggle_game();
                    }
                }
                Action::PushToTalk(pressed) => {
                    if let Some(input) = &self.input {
                        input.controls.audio.set_talk_pressed(pressed);
                    }
                }
            }
        }
        let mode = self.input.as_ref().map(|input| input.capture.mode());
        if let (Some(mode), Some(input)) = (mode, self.input.as_mut())
            && mode != input.mode
        {
            input.mode = mode;
            self.dispatch(Message::Guest(guest::Msg::ImmersiveChanged(
                mode == CaptureMode::Immersive,
            )));
        }
        let forwarding = self.input.as_ref().map(|input| input.capture.forwarding());
        if let (Some(forwarding), Some(input)) = (forwarding, self.input.as_mut())
            && forwarding != input.forwarding
        {
            input.forwarding = forwarding;
            self.dispatch(Message::Guest(guest::Msg::ForwardingChanged(forwarding)));
            self.window.request_redraw();
        }
    }

    pub(crate) fn grab(&mut self, grab: bool) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        if !grab {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            self.window.set_cursor_visible(true);
            input.confined = false;
            self.pointer_hidden = false;
            return;
        }
        match self.window.set_cursor_grab(CursorGrabMode::Locked) {
            Ok(()) => input.confined = false,
            Err(_) => match self.window.set_cursor_grab(CursorGrabMode::Confined) {
                Ok(()) => input.confined = true,
                Err(err) => {
                    tracing::warn!(error = %err, "could not capture the cursor");
                    input.capture.grab_failed();
                    self.app.toast(coroom_ui::theme::Tone::Warning, {
                        tracing::warn!(
                            error = tracing::field::display(&(err)),
                            "runner-could-not-capture-cursor"
                        );
                        t!("runner-could-not-capture-cursor").to_owned()
                    });
                    return;
                }
            },
        }
        self.window.set_cursor_visible(false);
    }
}
