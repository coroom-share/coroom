use super::*;

impl App {
    pub fn schedule_update_check(&mut self, due: bool) {
        self.update.next_check =
            (due && self.settings.updates.check && !crate::update::disabled_by_env())
                .then_some(self.now);
    }

    pub fn room_open(&self) -> bool {
        self.host.is_open() || self.in_room_as_guest()
    }

    pub fn update_commands(&mut self, commands: Vec<Command>) -> Vec<Effect> {
        let mut effects = Vec::new();
        for command in commands {
            if command == Command::Restart {
                effects.extend(self.flush_settings());
            }
            effects.push(Effect::UpdateCommand(command));
        }
        effects
    }

    pub(crate) fn update_report(&mut self, report: Report) -> Vec<Effect> {
        let commands = report.apply(&mut self.update.updater);
        let interval = self.settings.updates.interval_hours.max(1);
        let hours = self.update.updater.recheck_hours(interval);
        if hours < interval && self.settings.updates.check && !crate::update::disabled_by_env() {
            let soon = self.now + Duration::from_secs(u64::from(hours) * 3600);
            self.update.next_check = Some(self.update.next_check.map_or(soon, |at| at.min(soon)));
        }
        self.update_commands(commands)
    }

    pub(crate) fn protocol_rejected(&mut self) -> Vec<Effect> {
        let Some(account) = &self.account else {
            return Vec::new();
        };
        let (url, tcp_port) = (account.server.url.clone(), account.server.tcp_port);
        if self.update.probing_protocol || self.update.protocol_asked.as_ref() == Some(&url) {
            return Vec::new();
        }
        self.update.probing_protocol = true;
        self.update.protocol_asked = Some(url.clone());
        vec![Effect::ProbeProtocol { url, tcp_port }]
    }

    pub fn extra_update_check(&mut self) -> Vec<Effect> {
        if self.update.updater.release().is_some()
            || self
                .update
                .extra_check_at
                .is_some_and(|at| self.now.duration_since(at) < EXTRA_CHECK_BACKOFF)
        {
            return Vec::new();
        }
        let effects = self.check_updates(false);
        if !effects.is_empty() {
            self.update.extra_check_at = Some(self.now);
        }
        effects
    }

    pub(crate) fn protocol_checked(
        &mut self,
        host: String,
        result: Result<u16, String>,
    ) -> Vec<Effect> {
        self.update.probing_protocol = false;
        let protocol = match result {
            Ok(protocol) => protocol,
            Err(err) => {
                tracing::debug!(error = %err, "the server's protocol is unknown");
                return Vec::new();
            }
        };
        self.update.protocol = crate::update::protocol_gap(protocol).map(|gap| (host, gap));
        if matches!(
            self.update.protocol,
            Some((_, ProtocolGap::ClientOlder { .. }))
        ) {
            return self.extra_update_check();
        }
        Vec::new()
    }

    pub fn check_updates(&mut self, manual: bool) -> Vec<Effect> {
        if self.update.checking {
            return Vec::new();
        }
        if !manual && (!self.settings.updates.check || crate::update::disabled_by_env()) {
            return Vec::new();
        }
        self.update.checking = true;
        self.update.manual = manual;
        vec![Effect::CheckUpdates]
    }

    pub(crate) fn update_checked(
        &mut self,
        result: Result<Option<Release>, String>,
        at: u64,
    ) -> Vec<Effect> {
        let manual = std::mem::take(&mut self.update.manual);
        self.update.checking = false;
        let enabled = self.settings.updates.check && !crate::update::disabled_by_env();
        let hours = u64::from(self.settings.updates.interval_hours.max(1));
        self.update.next_check = enabled.then(|| self.now + Duration::from_secs(hours * 3600));
        match result {
            Ok(release) => {
                self.update.error = None;
                if manual {
                    match &release {
                        Some(release) => self.toast(
                            Tone::Info,
                            t!("app-there-is-version-new", version = release.version),
                        ),
                        None => self.toast(Tone::Success, t!("app-you-have-last-version")),
                    }
                }
                self.settings.updates.last_check = Some(at);
                let mut effects = vec![Effect::SaveSettings];
                if enabled {
                    let commands = self.update.updater.found(release);
                    effects.extend(self.update_commands(commands));
                }
                effects
            }
            Err(err) => {
                if manual {
                    self.toast(Tone::Warning, {
                        tracing::warn!(
                            error = tracing::field::display(&(err)),
                            "app-could-not-check-err"
                        );
                        t!("app-could-not-check-err").to_owned()
                    });
                }
                self.update.error = Some(err);
                Vec::new()
            }
        }
    }
}
