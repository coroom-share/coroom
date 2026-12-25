use super::*;

impl Runner {
    pub(crate) fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Ready, String> {
        let attributes = system::window_attributes(
            Window::default_attributes()
                .with_title(TITLE)
                .with_inner_size(LogicalSize::new(1180.0, 780.0))
                .with_min_inner_size(LogicalSize::new(760.0, 540.0)),
        );
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|err| t!("runner-could-not-open-window", err = err))?,
        );
        let instance = create_instance(Some(Box::new(event_loop.owned_display_handle())));
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|err| t!("runner-could-not-create-surface", err = err))?;
        let gpu = GpuContext::new(&instance, Some(&surface))
            .map_err(|err| t!("runner-could-not-prepare-gpu", err = err))?;
        let adapter = gpu.adapter_summary();
        tracing::info!(gpu = %adapter.name, backend = %adapter.backend, "window GPU");
        let size = window.inner_size();
        let settings_path = settings::path_in(&settings::data_dir());
        let (settings, warning) = Settings::load(&settings_path);
        let hdr_requested = settings.video.hdr;
        let setup = gpu
            .surface_setup_with(&surface, size.width, size.height, hdr_requested)
            .map_err(|err| t!("runner-could-not-prepare-window", err = err))?;
        configure_surface(&surface, &gpu.device, &setup.config)
            .map_err(|err| t!("runner-could-not-prepare-window", err = err))?;
        let hdr = make_hdr(&gpu, setup.hdr);
        let hdr_display = gpu.hdr_available(&surface);
        let compositor = Compositor::new(&gpu, surface, &setup, hdr);

        let appearance = system::read();
        let fonts = Fonts::detect(appearance.font.as_deref());
        let viewport = Viewport::with_physical_size(
            Size::new(size.width, size.height),
            window.scale_factor() as f32,
        );

        let proxy = Arc::new(Mutex::new(self.proxy.clone()));
        let message_proxy = Arc::clone(&proxy);
        let notify: Notify = Arc::new(move |message| {
            let _ = lock(&message_proxy).send_event(UserEvent::Message(Box::new(message)));
        });
        let wake_proxy = Arc::clone(&proxy);
        let wake: crate::ui::video::Wake = Arc::new(move || {
            let _ = lock(&wake_proxy).send_event(UserEvent::Redraw);
        });
        let shell = redraw_shell(&wake);
        let renderer = make_renderer(&gpu, setup.render_format, &shell);
        let drag_notify = Arc::clone(&notify);
        let watch_notify = Arc::clone(&notify);
        system::watch(Box::new(move |appearance| {
            watch_notify(Message::System(appearance));
        }));

        let mut app = App::new(settings, appearance, fonts, Instant::now());
        app.window = viewport.logical_size();
        app.scale = viewport.scale_factor();
        app.host.restore_tokens = crate::portal::load_restore_tokens();
        if let Some(warning) = warning {
            app.toast(coroom_ui::theme::Tone::Warning, warning);
        }
        let mut backend = Backend::new(
            notify,
            wake,
            gpu.importer(),
            decode_output_for(gpu.vulkan_share()),
            settings_path,
            Some(Arc::clone(&compositor)),
        );
        backend.set_hdr_display(hdr_display);
        match self.launch.take().unwrap_or(Launch::App) {
            Launch::App => {
                app.login.restoring = !app.settings.servers.is_empty();
                app.login.waiting_since = app.now;
                backend.execute(Effect::Restore, &app);
                backend.execute(Effect::LoadVideoSupport, &app);
                let updates = &app.settings.updates;
                let due = crate::update::due(
                    updates.last_check,
                    crate::update::unix_now(),
                    updates.interval_hours,
                ) || crate::update::left_unfinished();
                app.schedule_update_check(due);
                if let Some((version, reason)) = crate::update::blocked_install() {
                    app.update.updater.block(&version, &reason);
                }
                if let Some(err) = crate::update::take_install_failure() {
                    tracing::warn!(error = %err, "the last update did not install");
                    app.toast(
                        coroom_ui::theme::Tone::Error,
                        t!("update-could-not-install").to_owned(),
                    );
                }
            }
            Launch::Probe(options) => {
                app.probe = true;
                app.screen = Screen::Guest;
                let feed = backend.start_probe(options);
                let mut state = guest::State::new("local".to_owned(), feed, app.now);
                state.probe = true;
                state.host_name = Some(t!("runner-this-computer").to_owned());
                state.keys = true;
                app.guest = Some(state);
            }
            Launch::Join { identity, options } => {
                app.probe = true;
                app.screen = Screen::Guest;
                app.guest = Some(guest::State::new(
                    options.code.clone(),
                    crate::ui::video::VideoFeed::detached(),
                    app.now,
                ));
                backend.start_join(Some(*identity), *options);
            }
        }
        let clipboard = Clipboard::connect(
            Arc::clone(&window),
            event_loop.owned_display_handle(),
            Arc::new(move |event| {
                let drag = chat::PictureMsg::Drag(event);
                drag_notify(Message::Chat(chat::Msg::Picture(drag)));
            }),
        );
        let clock = frame_clock(&window);
        Ok(Ready {
            window,
            compositor,
            render_format: setup.render_format,
            hdr_requested,
            vsync_applied: false,
            gpu,
            renderer,
            shell,
            viewport,
            cache: user_interface::Cache::new(),
            clipboard,
            cursor: mouse::Cursor::Unavailable,
            modifiers: ModifiersState::default(),
            app,
            backend,
            input: None,
            resized: false,
            redraw_at: None,
            next_sync: Instant::now(),
            controllers: controllers::Reader::default(),
            ime: None,
            interaction: mouse::Interaction::None,
            pointer_hidden: false,
            pressing: false,
            quit: false,
            pending: Vec::new(),
            drops: Drops::of_window(),
            idle_inhibit: None,
            clock,
            last_frame: Instant::now(),
            video_fallback: None,
            ui_frame: false,
        })
    }
}
