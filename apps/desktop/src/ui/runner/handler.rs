use super::*;

impl ApplicationHandler<UserEvent> for Runner {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        let Some(ready) = self.ready.as_mut() else {
            return;
        };
        if let StartCause::ResumeTimeReached { .. } = cause {
            let now = Instant::now();
            let mut redraw = ready.app.next_tick().is_some_and(|at| at <= now);
            if ready.redraw_at.is_some_and(|at| at <= now) {
                ready.redraw_at = None;
                redraw = true;
            }
            if ready.video_fallback.is_some_and(|at| at <= now) {
                ready.video_fallback = None;
                redraw |= ready.compositor.ui_pending();
            }
            let reading = ready.input.is_some()
                || controllers::wanted(&ready.app)
                || ready.app.controllers.is_some();
            if reading && now >= ready.next_sync {
                ready.next_sync = now + INPUT_SYNC;
                if ready.input.is_some() {
                    ready.sync_input();
                }
                ready.sync_controllers();
                redraw = true;
            }
            ready.app.now = now;
            let effects = ready.app.update(Message::Tick);
            ready.run_effects(effects);
            if ready.should_exit() {
                event_loop.exit();
                return;
            }
            if redraw {
                ready.window.request_redraw();
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.ready.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(ready) => {
                ready.window.request_redraw();
                self.ready = Some(ready);
            }
            Err(err) => {
                self.error = Some(err);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let Some(ready) = self.ready.as_mut() else {
            return;
        };
        match event {
            UserEvent::Redraw => ready.window.request_redraw(),
            UserEvent::Message(message) => {
                ready.app.now = Instant::now();
                ready.dispatch(*message);
                ready.window.request_redraw();
            }
        }
        self.exit_if_done(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(ready) = self.ready.as_mut() else {
            return;
        };
        ready.window_event(event_loop, event);
        self.exit_if_done(event_loop);
    }

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _device: DeviceId,
        event: DeviceEvent,
    ) {
        let _ = event_loop;
        let DeviceEvent::MouseMotion { delta } = event else {
            return;
        };
        let Some(ready) = self.ready.as_mut() else {
            return;
        };
        let Some(input) = ready.input.as_mut() else {
            return;
        };
        let actions = input.capture.on_mouse_motion(delta.0, delta.1);
        if input.confined && !actions.is_empty() {
            let size = ready.window.inner_size();
            let _ = ready.window.set_cursor_position(PhysicalPosition::new(
                f64::from(size.width) / 2.0,
                f64::from(size.height) / 2.0,
            ));
        }
        ready.apply(actions);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(ready) = self.ready.as_mut() else {
            return;
        };
        if let Some(event) = ready.drops.flush() {
            ready.drag(event);
        }
        match ready.next_wake() {
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(ready) = self.ready.as_mut() {
            ready.save_settings_now();
            ready.detach_input();
            self.result = ready.backend.shutdown();
        }
    }
}

pub(crate) fn frame_clock(window: &Window) -> FrameClock {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let wayland = window
        .window_handle()
        .is_ok_and(|handle| matches!(handle.as_raw(), RawWindowHandle::Wayland(_)));
    if wayland {
        FrameClock::Compositor
    } else if cfg!(target_os = "windows") {
        FrameClock::Desktop
    } else {
        FrameClock::Monitor(monitor_period(window))
    }
}

pub(crate) fn monitor_period(window: &Window) -> Option<Duration> {
    FrameClock::period(
        window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz()),
    )
}

pub fn run(launch: Launch) -> Result<Option<Ended>, String> {
    crate::ui::ui_sound::install();
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|err| {
            let detail = err.to_string();
            let cause = detail
                .rsplit_once(": ")
                .map_or(detail.as_str(), |(_, cause)| cause);
            t!(
                "runner-not-there-is-screen-available-cause-test",
                cause = cause
            )
        })?;
    let mut runner = Runner {
        launch: Some(launch),
        proxy: event_loop.create_proxy(),
        ready: None,
        error: None,
        result: None,
    };
    let looped = event_loop.run_app(&mut runner);
    if let Some(mut ready) = runner.ready.take() {
        ready.window.set_visible(false);
        let result = ready.backend.shutdown();
        runner.result = runner.result.or(result);
    }
    if let Some(err) = runner.error {
        return Err(err);
    }
    looped.map_err(|err| t!("runner-error-loop-window", err = err))?;
    Ok(runner.result)
}
