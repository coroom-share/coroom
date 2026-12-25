use super::*;

impl Ready {
    pub(crate) fn sync_in_front(&mut self) {
        let in_front = self.video_in_front();
        let video = self.video_size();
        let Some(input) = self.input.as_mut() else {
            return;
        };
        input.capture.set_window_size(video.0, video.1);
        if let Some(gamepads) = &input.gamepads {
            gamepads.set_paused(guest::pad_paused(&self.app));
        }
        let actions = input.capture.set_in_front(in_front);
        self.apply(actions);
    }

    pub(crate) fn video_left(&self) -> f64 {
        f64::from(guest::video_left(&self.app)) * self.window.scale_factor()
    }

    pub(crate) fn video_size(&self) -> (u32, u32) {
        let size = self.window.inner_size();
        let left = self.video_left().round() as u32;
        (size.width.saturating_sub(left), size.height)
    }

    pub(crate) fn on_video<'e>(&self, event: &'e WindowEvent) -> std::borrow::Cow<'e, WindowEvent> {
        match event {
            WindowEvent::CursorMoved {
                device_id,
                position,
            } if guest::video_left(&self.app) > 0.0 => {
                std::borrow::Cow::Owned(WindowEvent::CursorMoved {
                    device_id: *device_id,
                    position: winit::dpi::PhysicalPosition::new(
                        position.x - self.video_left(),
                        position.y,
                    ),
                })
            }
            other => std::borrow::Cow::Borrowed(other),
        }
    }

    pub(crate) fn sync_controllers(&mut self) {
        let wanted = controllers::wanted(&self.app);
        let room = self.input.as_ref().map(|input| controllers::Room {
            capture: input.gamepads.as_ref(),
            failed: input.pads_error.is_some(),
        });
        if let Some(snapshot) = self
            .controllers
            .sync(room, wanted, &self.app.settings.input.pad)
        {
            self.dispatch(Message::Controllers(controllers::Msg::Seen(snapshot)));
        }
    }

    pub(crate) fn sync_input(&mut self) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        if let Some((width, height)) = input.controls.input.host_frame_size() {
            input.capture.set_host_frame(width, height);
        }
        let allowed = input.controls.input.allowed();
        let mut pads = None;
        {
            let slot = allowed.gamepad_slot;
            let link = guest::PadLink {
                raw: slot.and_then(|slot| input.controls.input.pad_mode(slot)),
                report: slot.and_then(|slot| input.controls.input.pad_report(slot)),
                error: input
                    .gamepads
                    .as_ref()
                    .map_or_else(|| input.pads_error.clone(), GamepadCapture::error),
                pressed: input
                    .gamepads
                    .as_ref()
                    .map(GamepadCapture::pressed)
                    .unwrap_or_default(),
            };
            let list = input
                .gamepads
                .as_ref()
                .map(GamepadCapture::pads)
                .unwrap_or_default();
            let now = (list, link);
            if input.pads.as_ref() != Some(&now) {
                input.pads = Some(now.clone());
                pads = Some(now);
            }
        }
        if allowed != input.capture.allowed() {
            if let Some(gamepads) = &input.gamepads {
                gamepads.set_slot(allowed.gamepad_slot);
            }
            let actions = input.capture.set_allowed(allowed);
            self.apply(actions);
        }
        if let Some((pads, link)) = pads {
            self.dispatch(Message::Guest(guest::Msg::Pads(pads, link)));
        }
    }

    pub(crate) fn video_in_front(&self) -> bool {
        self.input.is_some()
            && self.app.screen == Screen::Guest
            && self.app.dialog.is_none()
            && self.app.chat.pictures.viewer.is_none()
            && self
                .app
                .guest
                .as_ref()
                .is_some_and(|guest| guest.phase == Phase::Video && !guest.video_off)
    }

    pub(crate) fn talk_key(&mut self, key: &winit::event::KeyEvent) -> Option<Vec<Action>> {
        let pressed = key.state == ElementState::Pressed;
        let talks = self.talks_with_video_covered();
        if pressed && !talks {
            return None;
        }
        let capture = &mut self.input.as_mut()?.capture;
        capture
            .push_to_talk_key(key.physical_key, pressed, key.repeat)
            .filter(|actions| talks || !actions.is_empty())
    }

    fn talks_with_video_covered(&self) -> bool {
        let viewing = self.app.chat.pictures.viewer.is_some();
        self.input.is_some()
            && self.app.screen == Screen::Guest
            && self.app.dialog.is_none()
            && !self.app.chat.composing
            && self
                .app
                .guest
                .as_ref()
                .is_some_and(|guest| guest.phase == Phase::Video && (guest.video_off || viewing))
    }
}
