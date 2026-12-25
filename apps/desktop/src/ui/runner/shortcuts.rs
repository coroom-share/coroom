use super::*;

impl Ready {
    pub(crate) fn rail_shortcut(&self, code: KeyCode) -> bool {
        self.modifiers.control_key()
            && !self.modifiers.alt_key()
            && matches!(
                code,
                KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Comma
            )
    }

    pub(crate) fn over_rail(&self) -> bool {
        let left = guest::video_left(&self.app);
        left > 0.0 && self.cursor.position().is_some_and(|point| point.x < left)
    }

    pub(crate) fn room_shortcut(&mut self, code: KeyCode) -> bool {
        if !(self.modifiers.control_key() && self.modifiers.alt_key()) {
            return false;
        }
        if self.app.dialog.is_some() {
            return false;
        }
        let keys = shortcut_keys(&self.app.settings.input.shortcuts);
        if code == keys.chat && chat::active(&self.app) {
            self.dispatch(Message::Chat(chat::Msg::Toggle));
            return true;
        }
        if self.app.guest.is_none() {
            return false;
        }
        if code == keys.overlay {
            self.dispatch(Message::Guest(guest::Msg::ToggleStats));
        } else if code == keys.pads {
            self.dispatch(Message::Guest(guest::Msg::TogglePeople));
        } else if code == keys.video {
            self.dispatch(Message::Guest(guest::Msg::ToggleVideo));
        } else if code == keys.quit {
            let effects = guest::leave(&mut self.app);
            self.run_effects(effects);
        } else if code == keys.release {
            if let Some(input) = self.input.as_mut() {
                let actions = input.capture.release_forwarding();
                self.apply(actions);
            }
            self.dispatch(Message::Guest(guest::Msg::PressAlert));
        } else if let Some(input) = self.input.as_ref()
            && (code == keys.mic || code == keys.game)
        {
            if code == keys.mic {
                input.controls.audio.toggle_mic();
            } else {
                input.controls.audio.toggle_game();
            }
        } else {
            return false;
        }
        true
    }

    fn viewer_takes(&mut self, code: KeyCode) -> bool {
        if self.app.chat.pictures.viewer.is_none() || self.app.dialog.is_some() {
            return false;
        }
        match viewer_key(code, !self.modifiers.is_empty()) {
            ViewerKey::Step { forward } => {
                let step = chat::PictureMsg::Step { forward };
                self.dispatch(Message::Chat(chat::Msg::Picture(step)));
                true
            }
            ViewerKey::Nothing => true,
            ViewerKey::Other => false,
        }
    }

    pub(crate) fn shortcut(&mut self, code: KeyCode) -> bool {
        if self.room_shortcut(code) || self.viewer_takes(code) {
            return true;
        }
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();
        let shortcut = match code {
            KeyCode::KeyQ if ctrl => Shortcut::Quit,
            KeyCode::Comma if ctrl => Shortcut::Settings,
            KeyCode::Digit1 if ctrl && !alt => Shortcut::Go(Page::Home),
            KeyCode::Digit2 if ctrl && !alt => Shortcut::Go(Page::Friends),
            KeyCode::Digit3 if ctrl && !alt => Shortcut::Go(Page::Host),
            KeyCode::ArrowLeft if alt && !ctrl && !shift => Shortcut::Back,
            KeyCode::F11 => Shortcut::Fullscreen,
            KeyCode::Escape => Shortcut::Escape,
            KeyCode::Tab => {
                let mut interface = UserInterface::build(
                    self.app.view(),
                    self.viewport.logical_size(),
                    std::mem::take(&mut self.cache),
                    &mut self.renderer,
                );
                crate::ui::focus::move_focus(&mut interface, &self.renderer, shift);
                let typing =
                    chat::active(&self.app) && chat_focused(&mut interface, &self.renderer);
                self.cache = interface.into_cache();
                self.set_composing(typing);
                self.window.request_redraw();
                return true;
            }
            _ => return false,
        };
        self.dispatch(Message::Shortcut(shortcut));
        true
    }
}
