use super::*;

impl Guest {
    pub fn join(
        store: &dyn AccountStorage,
        devices: &Arc<Devices>,
        request: &JoinRequest,
        emit: Emit,
    ) -> Result<Arc<Guest>, Failure> {
        let config = remote_config(store, request.server.clone())?;
        let (identity, _) = store
            .load_identity()
            .map_err(|err| Failure::new(Sentence::new("error_saved_account"), err))?;
        let phone_decoders = lock(&devices.decoders).clone();
        let choices = coroom_session::codec::mediacodec::info::choose(phone_decoders.clone());
        tracing::info!("hardware decoders: {}", decoders_line(&choices));
        let decoders = DecoderSet::android(phone_decoders, devices.surface.clone());
        if decoders.is_empty() {
            return Err(Failure::new(
                Sentence::new("error_no_decoder"),
                "no hardware decoder for any codec Coroom uses",
            ));
        }
        let cursor = Arc::new(CursorSlot::default());
        let sink = SurfaceSink {
            cursor: Arc::clone(&cursor),
            shown: false,
        };
        let mut session = RemoteSession::guest(
            identity,
            config,
            request.code.trim(),
            decoders,
            Box::new(sink),
            None,
            Arc::new(LatencyLedger::new()),
        )
        .with_guest_audio(guest_audio(request, &emit));
        session.start()?;
        emit(UiEvent::JoinProgress {
            step: "server",
            done: true,
        });

        let input = session.input();
        let audio = session.audio();
        audio.set_mic_muted(request.mic_muted);
        audio.set_game_gain(request.game_volume.min(200) as f32 / 100.0);
        let mut touch = TouchMapper::new(*lock(&devices.touch_config));
        let _ = touch.set_mode(*lock(&devices.touch_mode));
        let (width, height) = *lock(&devices.view);
        touch.set_view(width, height);
        let link: Arc<dyn PadLink> = Arc::new(input.clone());
        let mut pads = AndroidPads::new(
            link,
            PadChoice::Auto,
            Box::new(EventMotors(Arc::clone(&emit))),
        );
        for (device_id, key) in lock(&devices.pads).iter() {
            pads.device_added(*device_id, key.clone());
        }
        let events = session.events();
        let guest = Arc::new(Guest {
            emit: Arc::clone(&emit),
            session: Mutex::new(Some(session)),
            outbox: Mutex::default(),
            input,
            audio,
            mic_open: Mutex::new(request.mic),
            touch: Mutex::new(touch),
            mouse: Mutex::new(Mouse::default()),
            pads: Arc::new(Mutex::new(pads)),
            cursor,
            relayed: AtomicBool::new(false),
            video_off: AtomicBool::new(false),
            decoders: choices,
            stop: Arc::new(AtomicBool::new(false)),
            poller: Mutex::new(None),
        });
        guest.show_outbox();
        guest.spawn_poller(Arc::clone(&emit));
        let forwarding = Arc::clone(&guest);
        thread::Builder::new()
            .name("coroom-events".to_owned())
            .spawn(move || forwarding.forward(&events, &emit))
            .map_err(|err| Failure::unknown(format!("the session did not start: {err}")))?;
        Ok(guest)
    }

    pub(super) fn spawn_poller(self: &Arc<Self>, emit: Emit) {
        let guest = Arc::downgrade(self);
        let stop = Arc::clone(&self.stop);
        let spawned = thread::Builder::new()
            .name("coroom-pads".to_owned())
            .spawn(move || {
                let mut allowed: Option<Allowed> = None;
                let mut pad_state: Option<UiEvent> = None;
                while !stop.load(Ordering::Acquire) {
                    let Some(guest) = guest.upgrade() else {
                        return;
                    };
                    let now = guest.input.allowed();
                    if allowed != Some(now) {
                        lock(&guest.pads).set_slot(now.gamepad_slot);
                        if allowed.is_some_and(|before| before.keyboard_mouse)
                            && !now.keyboard_mouse
                        {
                            for event in lock(&guest.touch).reset() {
                                guest.input.send(event);
                            }
                            guest.mouse_release();
                        }
                        emit(UiEvent::Permissions {
                            keyboard_mouse: now.keyboard_mouse,
                            gamepad_slot: now.gamepad_slot,
                        });
                        allowed = Some(now);
                    }
                    if let Some((width, height)) = guest.input.host_frame_size() {
                        lock(&guest.touch).set_host_frame(width, height);
                    }
                    lock(&guest.pads).poll();
                    let state = now.gamepad_slot.map(|slot| pad_state_event(&guest, slot));
                    if state != pad_state {
                        if let Some(event) = state.clone() {
                            emit(event);
                        }
                        pad_state = state;
                    }
                    drop(guest);
                    thread::sleep(IDLE_POLL);
                }
            });
        match spawned {
            Ok(handle) => *lock(&self.poller) = Some(handle),
            Err(err) => tracing::warn!(error = %err, "no gamepad thread"),
        }
    }

    pub fn leave(&self) {
        self.close_outbox();
        for event in lock(&self.touch).reset() {
            self.input.send(event);
        }
        self.mouse_release();
        if let Some(mut session) = lock(&self.session).take() {
            session.close();
        }
        if let Some(poller) = lock(&self.poller).take() {
            let _ = poller.join();
        }
    }
}
