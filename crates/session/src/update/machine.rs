use super::{Release, UpdateError};

mod events;
mod query;
mod reports;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Package(super::Package),
    Flatpak,
    Notice(NoticeOnly),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeOnly {
    Msix,
    Unpackaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Progress {
    pub fraction: f32,
    pub total_bytes: Option<u64>,
}

impl Progress {
    pub fn bytes(done: u64, total: u64) -> Self {
        Self {
            fraction: if total == 0 {
                0.0
            } else {
                (done as f64 / total as f64).clamp(0.0, 1.0) as f32
            },
            total_bytes: Some(total),
        }
    }

    pub fn percent(self) -> u32 {
        (self.fraction * 100.0).floor().clamp(0.0, 100.0) as u32
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    Idle,
    Notice,
    Downloading(Progress),
    Paused(Progress),
    Ready,
    Failed(UpdateError),
    InstallFailed(String),
    Unwritable(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Room,
    Metered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Failed(UpdateError),
    Unwritable(String),
    Later,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Download { release: Release, generation: u64 },
    Pause,
    Discard,
    Restart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeNotice {
    None,
    Available,
    Ready { can_restart: bool },
    Failed(UpdateError),
    InstallFailed(String),
    Unwritable(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Updater {
    channel: Channel,
    auto: bool,
    room_open: bool,
    held: bool,
    metered: bool,
    release: Option<Release>,
    stage: Stage,
    restart_when_ready: bool,
    manual: bool,
    generation: u64,
    later: bool,
    blocked: Option<(String, String)>,
}

impl Updater {
    pub fn new(channel: Channel, auto: bool) -> Self {
        Self {
            channel,
            auto,
            room_open: false,
            held: false,
            metered: false,
            release: None,
            stage: Stage::Idle,
            restart_when_ready: false,
            manual: false,
            generation: 0,
            later: false,
            blocked: None,
        }
    }
}
