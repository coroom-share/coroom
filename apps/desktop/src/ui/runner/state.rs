use super::*;

impl Ready {
    pub(crate) fn input_taken(&self) -> bool {
        self.input
            .as_ref()
            .is_some_and(|input| input.capture.grabbed())
            || self.app.guest.as_ref().is_some_and(|guest| guest.immersive)
    }

    pub(crate) fn reread_appearance(&mut self, theme: Option<winit::window::Theme>) {
        let mut appearance = system::read();
        if appearance.mode.is_none() {
            appearance.mode = theme.map(|theme| match theme {
                winit::window::Theme::Dark => coroom_ui::theme::Mode::Dark,
                winit::window::Theme::Light => coroom_ui::theme::Mode::Light,
            });
        }
        self.dispatch(Message::System(appearance));
    }

    pub(crate) fn reread_monitor(&mut self) {
        if let FrameClock::Monitor(_) = self.clock {
            self.clock = FrameClock::Monitor(monitor_period(&self.window));
        }
    }

    pub(crate) fn apply_state(
        &mut self,
        state: Option<(mouse::Interaction, window::RedrawRequest, InputMethod)>,
    ) {
        let Some((mouse_interaction, redraw_request, input_method)) = state else {
            return;
        };
        let grabbed = self
            .input
            .as_ref()
            .is_some_and(|input| input.capture.grabbed());
        let hide = self.app.hides_pointer();
        if !grabbed && (mouse_interaction != self.interaction || hide != self.pointer_hidden) {
            match conversion::mouse_interaction(mouse_interaction).filter(|_| !hide) {
                Some(icon) => {
                    self.window.set_cursor(icon);
                    self.window.set_cursor_visible(true);
                }
                None => self.window.set_cursor_visible(false),
            }
            self.interaction = mouse_interaction;
            self.pointer_hidden = hide;
        }
        match redraw_request {
            window::RedrawRequest::NextFrame => self.ui_frame = true,
            window::RedrawRequest::At(at) => self.redraw_at(at),
            window::RedrawRequest::Wait => {}
        }
        self.input_method(input_method);
    }

    pub(crate) fn should_exit(&self) -> bool {
        self.quit || (self.app.probe && self.app.screen != Screen::Guest)
    }

    pub(crate) fn input_method(&mut self, method: InputMethod) {
        match method {
            InputMethod::Disabled => {
                if self.ime.take().is_some() {
                    self.window.set_ime_allowed(false);
                }
            }
            InputMethod::Enabled {
                cursor, purpose, ..
            } => {
                if self.ime.is_none() {
                    self.window.set_ime_allowed(true);
                }
                if self.ime != Some((cursor, purpose)) {
                    self.window.set_ime_cursor_area(
                        LogicalPosition::new(cursor.x, cursor.y),
                        LogicalSize::new(cursor.width, cursor.height),
                    );
                    self.window
                        .set_ime_purpose(conversion::ime_purpose(purpose));
                    self.ime = Some((cursor, purpose));
                }
            }
        }
    }

    pub(crate) fn next_wake(&self) -> Option<Instant> {
        let mut next = self.app.next_tick();
        let mut consider = |at: Option<Instant>| {
            if let Some(at) = at {
                next = Some(next.map_or(at, |next: Instant| next.min(at)));
            }
        };
        consider(self.redraw_at);
        consider(self.video_fallback);
        if self.input.is_some() || controllers::wanted(&self.app) || self.app.controllers.is_some()
        {
            consider(Some(self.next_sync));
        }
        next
    }

    pub(crate) fn sync_idle_inhibit(&mut self) {
        let wanted = self.app.wants_idle_inhibit();
        if wanted && self.idle_inhibit.is_none() {
            self.idle_inhibit = Some(crate::inhibit::IdleInhibitor::start(t!(
                "runner-stream-in-progress"
            )));
        } else if !wanted {
            self.idle_inhibit = None;
        }
    }

    pub(crate) fn save_settings_now(&mut self) {
        if self.app.flush_settings().is_some() {
            self.backend.save_settings(&self.app, true);
        }
    }
}
