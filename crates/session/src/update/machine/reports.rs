use super::{Channel, Command, Failure, NoticeOnly, Progress, Stage, Updater};

impl Updater {
    pub fn progress(&mut self, generation: u64, progress: Progress) {
        if generation != self.generation {
            return;
        }
        if let Stage::Downloading(current) = &mut self.stage {
            *current = progress;
        }
    }

    pub fn paused(&mut self, generation: u64, progress: Progress) {
        if generation != self.generation {
            return;
        }
        self.held = false;
        if let Stage::Paused(current) | Stage::Downloading(current) = &mut self.stage {
            *current = progress;
        }
    }

    pub fn held(&mut self, generation: u64, progress: Progress) {
        if generation != self.generation {
            return;
        }
        if let Stage::Downloading(_) = self.stage {
            self.stage = Stage::Paused(progress);
            self.held = true;
        }
    }

    pub fn resumed(&mut self, generation: u64) {
        if generation != self.generation || !self.held {
            return;
        }
        self.held = false;
        if let Stage::Paused(progress) = self.stage {
            self.stage = Stage::Downloading(progress);
        }
    }

    pub fn finished(&mut self, generation: u64, result: Result<(), Failure>) -> Vec<Command> {
        if generation != self.generation
            || !matches!(self.stage, Stage::Downloading(_) | Stage::Paused(_))
        {
            return Vec::new();
        }
        self.held = false;
        self.manual = false;
        let restart = std::mem::take(&mut self.restart_when_ready);
        match result {
            Ok(()) => {
                self.stage = Stage::Ready;
                if restart && !self.room_open {
                    return vec![Command::Restart];
                }
            }
            Err(Failure::Failed(err)) => self.stage = Stage::Failed(err),
            Err(Failure::Unwritable(folder)) => self.stage = Stage::Unwritable(folder),
            Err(Failure::Later) => {
                self.stage = Stage::Idle;
                self.release = None;
                self.later = true;
            }
            Err(Failure::Unsupported) => {
                self.channel = Channel::Notice(NoticeOnly::Unpackaged);
                self.stage = Stage::Notice;
            }
        }
        Vec::new()
    }

    pub fn retry(&mut self) -> Vec<Command> {
        if !matches!(
            self.stage,
            Stage::Failed(_) | Stage::InstallFailed(_) | Stage::Unwritable(_)
        ) || !self.installs()
        {
            return Vec::new();
        }
        self.manual = true;
        self.start(Progress::default())
    }

    pub fn restart(&mut self) -> Option<Command> {
        self.can_restart().then_some(Command::Restart)
    }

    pub fn update_now(&mut self) -> Vec<Command> {
        if self.release.is_none() || !self.installs() || self.room_open {
            return Vec::new();
        }
        match &self.stage {
            Stage::Ready => self.restart().into_iter().collect(),
            Stage::Downloading(_) => {
                self.restart_when_ready = true;
                self.manual = true;
                Vec::new()
            }
            Stage::Paused(progress) => {
                let progress = *progress;
                self.restart_when_ready = true;
                self.manual = true;
                if self.held {
                    return Vec::new();
                }
                self.start(progress)
            }
            Stage::Idle
            | Stage::Notice
            | Stage::Failed(_)
            | Stage::InstallFailed(_)
            | Stage::Unwritable(_) => {
                self.restart_when_ready = true;
                self.manual = true;
                self.start(Progress::default())
            }
        }
    }
}
