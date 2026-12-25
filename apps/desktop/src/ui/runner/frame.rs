use super::*;

impl Ready {
    pub(crate) fn reconfigure(&mut self) {
        let size = self.window.inner_size();
        self.viewport = Viewport::with_physical_size(
            Size::new(size.width.max(1), size.height.max(1)),
            self.window.scale_factor() as f32,
        );
        self.compositor.resize(size.width, size.height);
        self.resized = false;
        self.app.window = self.viewport.logical_size();
        self.app.scale = self.viewport.scale_factor();
    }

    pub(crate) fn apply_hdr(&mut self) {
        let wanted = self.app.settings.video.hdr;
        if wanted == self.hdr_requested {
            return;
        }
        self.hdr_requested = wanted;
        let size = self.window.inner_size();
        let setup = match self
            .compositor
            .configure_hdr(&self.gpu, size.width, size.height, wanted)
        {
            Ok(setup) => setup,
            Err(err) => {
                tracing::warn!(error = %err, "could not reconfigure the surface");
                return;
            }
        };
        if wanted && setup.hdr.is_none() {
            tracing::info!("the display does not expose HDR: HDR video is shown tone mapped");
        }
        if setup.render_format != self.render_format {
            self.render_format = setup.render_format;
            self.renderer = make_renderer(&self.gpu, self.render_format, &self.shell);
            self.cache = user_interface::Cache::new();
        }
        self.window.request_redraw();
    }

    pub(crate) fn apply_vsync(&mut self) {
        let wanted = self.app.settings.video.vsync;
        if wanted != self.vsync_applied {
            self.vsync_applied = wanted;
            self.compositor.set_vsync(wanted);
            self.window.request_redraw();
        }
    }

    pub(crate) fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        self.last_frame = now;
        self.apply_hdr();
        self.apply_vsync();
        if self.resized {
            self.reconfigure();
        }
        self.app.now = now;
        let effects = self.app.update(Message::Tick);
        self.run_effects(effects);
        if self.should_exit() {
            event_loop.exit();
            return;
        }
        let mut events = std::mem::take(&mut self.pending);
        events.push(UiEvent::Window(window::Event::RedrawRequested(now)));
        let mut pass = self.pass(&events, true);
        self.apply_state(pass.state.take());
        if !pass.messages.is_empty() || pass.typing != self.app.chat.composing {
            for message in pass.messages {
                self.dispatch(message);
            }
            self.set_composing(pass.typing);
            if self.should_exit() {
                event_loop.exit();
                return;
            }
            pass = self.pass(
                &[UiEvent::Window(window::Event::RedrawRequested(now))],
                true,
            );
            self.apply_state(pass.state.take());
        }
        let video = if self.app.video_in_front() {
            self.compositor.video_interval(now)
        } else {
            None
        };
        let present = if video.is_some() {
            Present::WithVideo
        } else {
            Present::Now
        };
        let format = self.render_format;
        let renderer = &mut self.renderer;
        let viewport = &self.viewport;
        let window = &self.window;
        self.compositor.draw_ui(
            self.app.backdrop(),
            present,
            |target| {
                let _ = renderer.present(Some(Color::TRANSPARENT), format, target, viewport);
            },
            || window.pre_present_notify(),
        );
        self.app.ui_draws.record(now.elapsed());
        if !pass.messages.is_empty() {
            for message in pass.messages {
                self.dispatch(message);
            }
            self.window.request_redraw();
        }
        self.set_composing(pass.typing);
        self.schedule_frame(now, video);
    }

    pub(crate) fn schedule_frame(&mut self, now: Instant, video: Option<Duration>) {
        let animating = (self.app.animating()
            || self.app.keeps_refresh()
            || std::mem::take(&mut self.ui_frame))
            && !self.input_taken()
            && !self.app.window_hidden;
        if !animating && video.is_none() {
            return;
        }
        let next = pacing::next_frame(
            self.clock,
            now,
            self.last_frame,
            video,
            pacing::desktop_vblank,
        );
        match next {
            NextFrame::Request => self.window.request_redraw(),
            NextFrame::At(at) => self.redraw_at(at),
            NextFrame::WithVideo { fallback } => {
                if animating {
                    self.compositor.want_ui_frame();
                }
                self.video_fallback = Some(fallback);
            }
            NextFrame::Never => {}
        }
    }

    pub(crate) fn redraw_at(&mut self, at: Instant) {
        self.redraw_at = Some(self.redraw_at.map_or(at, |old| old.min(at)));
    }
}
