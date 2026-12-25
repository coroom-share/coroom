use super::*;

impl Ready {
    pub(crate) fn queue(&mut self, event: UiEvent) {
        if matches!(event, UiEvent::Mouse(mouse::Event::CursorMoved { .. }))
            && matches!(
                self.pending.last(),
                Some(UiEvent::Mouse(mouse::Event::CursorMoved { .. }))
            )
        {
            self.pending.pop();
        }
        self.pending.push(event);
    }

    pub(crate) fn pass(&mut self, events: &[UiEvent], draw: bool) -> Pass {
        let mut messages = Vec::new();
        let mut theme = self.app.theme;
        let input_taken = self.input_taken();
        theme.motion = if input_taken {
            coroom_ui::motion::Motion::OFF
        } else {
            self.app.motion()
        };
        crate::ui::ui_sound::set_muted(
            input_taken || (self.app.fullscreen && self.app.video_in_front()),
        );
        crate::ui::ui_sound::configure(
            self.app.settings.notifications.interface_gain(),
            self.app.settings.audio.speaker.as_deref(),
        );
        let mut interface = UserInterface::build(
            self.app.view(),
            self.viewport.logical_size(),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let (state, statuses) = interface.update(
            events,
            self.cursor,
            &mut self.renderer,
            &mut self.clipboard,
            &mut messages,
        );
        let state = match state {
            user_interface::State::Updated {
                mouse_interaction,
                redraw_request,
                input_method,
                ..
            } => Some((mouse_interaction, redraw_request, input_method)),
            user_interface::State::Outdated => None,
        };
        let typing = chat::active(&self.app) && chat_focused(&mut interface, &self.renderer);
        if draw {
            interface.draw(
                &mut self.renderer,
                &theme,
                &renderer::Style {
                    text_color: theme.text_color(),
                },
                self.cursor,
            );
        }
        self.cache = interface.into_cache();
        Pass {
            messages,
            typing,
            state,
            statuses,
        }
    }

    pub(crate) fn process_now(&mut self, event: UiEvent) -> bool {
        let mut events = std::mem::take(&mut self.pending);
        events.push(event);
        let pass = self.pass(&events, false);
        let captured = pass.statuses.last() == Some(&Status::Captured);
        for message in pass.messages {
            self.dispatch(message);
        }
        self.set_composing(pass.typing);
        self.window.request_redraw();
        captured
    }

    pub(crate) fn set_composing(&mut self, typing: bool) {
        if !typing_settles(self.app.chat.composing, typing, self.pressing) {
            return;
        }
        if typing {
            self.release_game_keys();
        }
        self.dispatch(Message::Chat(chat::Msg::Composing(typing)));
    }

    pub(crate) fn release_game_keys(&mut self) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        let actions = input.capture.release_held();
        self.apply(actions);
    }

    pub(crate) fn focus_chat(&mut self, on: bool) {
        use iced_core::widget::operation::focusable;
        self.operate(if on {
            Box::new(focusable::focus(iced_core::widget::Id::new(chat::INPUT_ID)))
        } else {
            Box::new(focusable::unfocus())
        });
        if on {
            self.release_game_keys();
        }
    }

    fn operate(&mut self, mut op: Box<dyn iced_core::widget::Operation>) {
        let mut interface = UserInterface::build(
            self.app.view(),
            self.viewport.logical_size(),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        interface.operate(&self.renderer, op.as_mut());
        self.cache = interface.into_cache();
        self.window.request_redraw();
    }

    pub(crate) fn dispatch(&mut self, message: Message) {
        let attach = matches!(
            &message,
            Message::Event(crate::ui::app::Event::GuestStarted(Ok(_)))
        );
        let effects = self.app.update(message);
        if attach {
            self.attach_input();
        }
        self.run_effects(effects);
        if self.app.guest.is_none() && self.input.is_some() {
            self.detach_input();
        }
        self.sync_idle_inhibit();
    }

    pub(crate) fn run_effects(&mut self, effects: Vec<Effect>) {
        self.backend
            .update_room(self.app.update.updater.room_open());
        for effect in effects {
            match effect {
                Effect::Copy(text) => {
                    self.clipboard.write(Kind::Standard, text);
                    coroom_ui::sound::cue(coroom_ui::sound::Cue::Copied);
                }
                Effect::SetFullscreen(on) => {
                    self.window
                        .set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
                    let more = self.app.update(Message::FullscreenChanged(on));
                    self.run_effects(more);
                }
                Effect::Quit => self.quit = true,
                Effect::UpdateCommand(crate::update::Command::Restart) => {
                    crate::update::request_restart();
                    self.quit = true;
                }
                Effect::FocusChat(on) => self.focus_chat(on),
                Effect::CursorToEnd(id) => self.operate(Box::new(
                    iced_core::widget::operation::text_input::move_cursor_to_end(
                        iced_core::widget::Id::new(id),
                    ),
                )),
                Effect::SetImmersive(on) => {
                    if let Some(input) = self.input.as_mut() {
                        let actions = input.capture.set_immersive(on);
                        self.apply(actions);
                    }
                }
                Effect::SetPadChoice(choice) => {
                    if let Some(gamepads) = self.input.as_ref().and_then(|i| i.gamepads.as_ref()) {
                        gamepads.set_choice(choice);
                    }
                }
                Effect::RescanControllers => self
                    .controllers
                    .rescan(self.input.as_ref().and_then(|i| i.gamepads.as_ref())),
                Effect::SaveSettings => {
                    if let Some(input) = self.input.as_mut() {
                        input
                            .capture
                            .set_shortcuts(shortcut_keys(&self.app.settings.input.shortcuts));
                    }
                    self.backend.execute(Effect::SaveSettings, &self.app);
                }
                other => self.backend.execute(other, &self.app),
            }
        }
        self.sync_in_front();
    }
}
