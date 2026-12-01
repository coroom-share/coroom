use super::{Channel, Command, Progress, Release, Stage, Updater};

impl Updater {
    fn same_release(&self, release: &Release) -> bool {
        self.release
            .as_ref()
            .is_some_and(|known| known.version == release.version)
    }

    fn must_wait(&self) -> bool {
        self.room_open || self.held || (self.metered && !self.manual)
    }

    pub(super) fn start(&mut self, from: Progress) -> Vec<Command> {
        let Some(release) = self.release.clone() else {
            return Vec::new();
        };
        if self.must_wait() {
            self.stage = Stage::Paused(from);
            return Vec::new();
        }
        self.stage = Stage::Downloading(from);
        self.generation += 1;
        vec![Command::Download {
            release,
            generation: self.generation,
        }]
    }

    fn discard(&mut self) -> Command {
        self.generation += 1;
        self.held = false;
        Command::Discard
    }

    pub fn found(&mut self, release: Option<Release>) -> Vec<Command> {
        self.later = false;
        let Some(release) = release else {
            if matches!(
                self.stage,
                Stage::Downloading(_) | Stage::Paused(_) | Stage::Ready
            ) {
                return Vec::new();
            }
            self.release = None;
            self.stage = Stage::Idle;
            self.restart_when_ready = false;
            return Vec::new();
        };
        if self.same_release(&release)
            && matches!(
                self.stage,
                Stage::Downloading(_) | Stage::Paused(_) | Stage::Ready | Stage::InstallFailed(_)
            )
        {
            return Vec::new();
        }
        let replaced =
            matches!(self.stage, Stage::Ready | Stage::Paused(_)) && !self.same_release(&release);
        self.release = Some(release);
        let mut commands = Vec::new();
        if replaced {
            commands.push(self.discard());
        }
        if !self.installs() {
            self.stage = Stage::Notice;
            return commands;
        }
        let blocked = self.blocked.as_ref().and_then(|(version, reason)| {
            self.release
                .as_ref()
                .is_some_and(|release| &release.version == version)
                .then(|| reason.clone())
        });
        if let Some(reason) = blocked {
            self.stage = Stage::InstallFailed(reason);
            return commands;
        }
        self.manual = false;
        commands.extend(self.start(Progress::default()));
        commands
    }

    pub fn set_auto(&mut self, auto: bool) -> Vec<Command> {
        if self.auto == auto {
            return Vec::new();
        }
        self.auto = auto;
        if self.release.is_none() || matches!(self.channel, Channel::Notice(_)) {
            return Vec::new();
        }
        if auto {
            return match self.stage {
                Stage::Notice | Stage::Failed(_) | Stage::Unwritable(_) => {
                    self.manual = false;
                    self.start(Progress::default())
                }
                _ => Vec::new(),
            };
        }
        let commands = self.stop();
        self.stage = Stage::Notice;
        self.restart_when_ready = false;
        self.manual = false;
        commands
    }

    fn stop(&mut self) -> Vec<Command> {
        match self.stage {
            Stage::Downloading(_) => vec![Command::Pause, self.discard()],
            Stage::Paused(_) | Stage::Ready => {
                if self.held {
                    vec![Command::Pause, self.discard()]
                } else {
                    vec![self.discard()]
                }
            }
            _ => Vec::new(),
        }
    }

    pub fn disable(&mut self) -> Vec<Command> {
        let commands = self.stop();
        self.release = None;
        self.stage = Stage::Idle;
        self.restart_when_ready = false;
        self.manual = false;
        self.later = false;
        commands
    }

    pub fn set_room_open(&mut self, open: bool) -> Vec<Command> {
        if self.room_open == open {
            return Vec::new();
        }
        self.room_open = open;
        if open {
            self.restart_when_ready = false;
            return self.hold_on();
        }
        self.go_on()
    }

    pub fn set_metered(&mut self, metered: bool) -> Vec<Command> {
        if self.metered == metered {
            return Vec::new();
        }
        self.metered = metered;
        if metered {
            if self.manual {
                return Vec::new();
            }
            return self.hold_on();
        }
        self.go_on()
    }

    fn hold_on(&mut self) -> Vec<Command> {
        match &self.stage {
            Stage::Downloading(progress) => {
                self.stage = Stage::Paused(*progress);
                vec![Command::Pause]
            }
            Stage::Paused(_) if self.held => {
                self.held = false;
                vec![Command::Pause]
            }
            _ => Vec::new(),
        }
    }

    fn go_on(&mut self) -> Vec<Command> {
        match &self.stage {
            Stage::Paused(progress) if !self.must_wait() => {
                let progress = *progress;
                self.start(progress)
            }
            _ => Vec::new(),
        }
    }
}
