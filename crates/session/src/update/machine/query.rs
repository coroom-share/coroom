use super::{Channel, HomeNotice, Release, Stage, Updater, Wait};

impl Updater {
    pub fn channel(&self) -> Channel {
        self.channel
    }

    pub fn release(&self) -> Option<&Release> {
        self.release.as_ref()
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn room_open(&self) -> bool {
        self.room_open
    }

    pub fn auto(&self) -> bool {
        self.auto
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn waiting(&self) -> Option<Wait> {
        if !matches!(self.stage, Stage::Paused(_)) {
            return None;
        }
        if self.metered && !self.manual && !self.room_open && !self.held {
            Some(Wait::Metered)
        } else {
            Some(Wait::Room)
        }
    }

    pub fn recheck_hours(&self, interval_hours: u32) -> u32 {
        if self.later { 1 } else { interval_hours.max(1) }
    }

    pub fn installs(&self) -> bool {
        self.auto && !matches!(self.channel, Channel::Notice(_))
    }

    pub fn can_restart(&self) -> bool {
        self.stage == Stage::Ready && !self.room_open
    }

    pub fn restart_when_ready(&self) -> bool {
        self.restart_when_ready
    }

    pub fn blocked(&self) -> Option<(&str, &str)> {
        self.blocked
            .as_ref()
            .map(|(version, reason)| (version.as_str(), reason.as_str()))
    }

    pub fn block(&mut self, version: &str, reason: &str) {
        self.blocked = Some((version.to_owned(), reason.to_owned()));
    }

    pub fn home_notice(&self) -> HomeNotice {
        if self.release.is_none() {
            return HomeNotice::None;
        }
        match &self.stage {
            Stage::Idle | Stage::Downloading(_) | Stage::Paused(_) => HomeNotice::None,
            Stage::Notice => HomeNotice::Available,
            Stage::Ready => HomeNotice::Ready {
                can_restart: !self.room_open,
            },
            Stage::Failed(err) => HomeNotice::Failed(err.clone()),
            Stage::InstallFailed(err) => HomeNotice::InstallFailed(err.clone()),
            Stage::Unwritable(folder) => HomeNotice::Unwritable(folder.clone()),
        }
    }
}
