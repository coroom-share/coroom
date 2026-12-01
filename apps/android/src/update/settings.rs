use super::*;

impl Updates {
    pub fn configure(self: &Arc<Self>, config: Config, emit: &Emit) {
        let commands = {
            let mut state = lock(&self.state);
            let dir = PathBuf::from(config.dir);
            remove_installed(&dir);
            state.cached_newer = state.dir.is_none() && newest_apk(&dir).is_some();
            state.dir = Some(dir);
            if config.notice_only
                && state.updater.channel() != Channel::Notice(NoticeOnly::Unpackaged)
            {
                state.updater = Updater::new(Channel::Notice(NoticeOnly::Unpackaged), config.auto);
            }
            state.interval_hours = config.interval_hours.max(1);
            state.last_check = config.last_check.max(state.last_check);
            let mut commands = state.updater.set_auto(config.auto);
            if state.enabled && !config.check {
                commands.extend(state.updater.disable());
            }
            state.enabled = config.check;
            commands
        };
        self.run(commands, emit);
        self.publish(emit);
    }

    pub fn check_with(
        self: &Arc<Self>,
        manual: bool,
        emit: &Emit,
        fetch: impl FnOnce() -> Result<Option<Release>, String>,
    ) -> bool {
        {
            let mut state = lock(&self.state);
            let hours = state.updater.recheck_hours(state.interval_hours);
            let due =
                shared::due(state.last_check, shared::unix_now(), hours) || state.cached_newer;
            if state.checking || (!manual && !(state.enabled && due)) {
                return false;
            }
            state.checking = true;
            state.cached_newer = false;
        }
        self.publish(emit);
        let result = fetch();
        let commands = {
            let mut state = lock(&self.state);
            state.checking = false;
            match result {
                Ok(release) => {
                    state.check_error = None;
                    state.last_check = Some(shared::unix_now());
                    if state.enabled {
                        state.updater.found(release)
                    } else {
                        Vec::new()
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, "the update check failed");
                    state.check_error = Some(err);
                    Vec::new()
                }
            }
        };
        self.run(commands, emit);
        self.publish(emit);
        true
    }

    pub fn check(self: &Arc<Self>, manual: bool, emit: &Emit) -> bool {
        self.check_with(manual, emit, || {
            shared::check(CURRENT).map_err(|err| err.to_string())
        })
    }

    pub fn check_extra(self: &Arc<Self>, emit: &Emit) -> bool {
        self.check_extra_with(emit, || {
            shared::check(CURRENT).map_err(|err| err.to_string())
        })
    }

    pub fn check_extra_with(
        self: &Arc<Self>,
        emit: &Emit,
        fetch: impl FnOnce() -> Result<Option<Release>, String>,
    ) -> bool {
        {
            let mut state = lock(&self.state);
            let now = shared::unix_now();
            let recent = state
                .last_extra
                .is_some_and(|at| at <= now && now - at < EXTRA_CHECK_BACKOFF_SECS);
            if !state.enabled || state.updater.release().is_some() || recent {
                return false;
            }
            state.last_extra = Some(now);
        }
        self.check_with(true, emit, fetch)
    }

    pub fn set_metered(self: &Arc<Self>, metered: bool, emit: &Emit) {
        let commands = lock(&self.state).updater.set_metered(metered);
        self.run(commands, emit);
        self.publish(emit);
    }

    pub fn set_enabled(self: &Arc<Self>, enabled: bool, emit: &Emit) {
        let commands = {
            let mut state = lock(&self.state);
            state.enabled = enabled;
            if enabled {
                Vec::new()
            } else {
                state.updater.disable()
            }
        };
        self.run(commands, emit);
        self.publish(emit);
    }

    pub fn set_auto(self: &Arc<Self>, auto: bool, emit: &Emit) {
        let commands = lock(&self.state).updater.set_auto(auto);
        self.run(commands, emit);
        self.publish(emit);
    }

    pub fn set_room_open(self: &Arc<Self>, open: bool, emit: &Emit) {
        let commands = {
            let mut state = lock(&self.state);
            if state.updater.room_open() == open {
                return;
            }
            state.updater.set_room_open(open)
        };
        self.run(commands, emit);
        self.publish(emit);
    }

    pub fn retry(self: &Arc<Self>, emit: &Emit) {
        let commands = lock(&self.state).updater.retry();
        self.run(commands, emit);
        self.publish(emit);
    }

    pub fn update_now(self: &Arc<Self>, emit: &Emit) {
        let commands = lock(&self.state).updater.update_now();
        self.run(commands, emit);
        self.publish(emit);
    }

    pub fn install(&self) -> Result<String, String> {
        let state = lock(&self.state);
        if !state.updater.can_restart() {
            return Err(CANNOT_INSTALL.to_owned());
        }
        self.apk_path(&state)
            .ok_or_else(|| CANNOT_INSTALL.to_owned())
    }
}
