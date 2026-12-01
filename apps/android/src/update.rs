use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};

use coroom_session::update::{
    self as shared, Channel, Command, DownloadControl, Downloaded, Failure, NoticeOnly, Package,
    Progress, Release, Stage, Updater, Wait,
};
use serde::{Deserialize, Serialize};

use crate::events::UiEvent;
use crate::guest::Emit;
use crate::sentence::{self, Sentence};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

pub const CANNOT_INSTALL: &str = "leave the room to install the new version";

const EXTRA_CHECK_BACKOFF_SECS: u64 = 3600;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UpdateView {
    pub stage: &'static str,
    pub version: Option<String>,
    pub url: String,
    pub current: &'static str,
    pub percent: u32,
    pub total_bytes: Option<u64>,
    pub error: Option<Sentence>,
    pub waiting: Option<&'static str>,
    pub room_open: bool,
    pub can_install: bool,
    pub auto: bool,
    pub enabled: bool,
    pub checking: bool,
    pub last_check: Option<u64>,
    pub check_error: Option<Sentence>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub dir: String,
    #[serde(default = "yes")]
    pub check: bool,
    #[serde(default = "yes")]
    pub auto: bool,
    #[serde(default = "day")]
    pub interval_hours: u32,
    #[serde(default)]
    pub last_check: Option<u64>,
    #[serde(default)]
    pub notice_only: bool,
}

fn yes() -> bool {
    true
}

fn day() -> u32 {
    24
}

struct State {
    updater: Updater,
    enabled: bool,
    dir: Option<PathBuf>,
    interval_hours: u32,
    checking: bool,
    last_check: Option<u64>,
    check_error: Option<String>,
    cached_newer: bool,
    last_extra: Option<u64>,
}

type Job = Box<dyn FnOnce() + Send>;

pub struct Updates {
    state: Mutex<State>,
    running: Mutex<Option<Arc<DownloadControl>>>,
    generation: AtomicU64,
    jobs: Mutex<Option<mpsc::Sender<Job>>>,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                updater: Updater::new(Channel::Package(Package::AndroidApk), true),
                enabled: false,
                dir: None,
                interval_hours: day(),
                checking: false,
                last_check: None,
                check_error: None,
                cached_newer: false,
                last_extra: None,
            }),
            running: Mutex::new(None),
            generation: AtomicU64::new(0),
            jobs: Mutex::new(None),
        }
    }
}

impl Updates {
    pub fn view(&self) -> UpdateView {
        let state = lock(&self.state);
        let updater = &state.updater;
        let release = updater.release();
        let (stage, progress, error) = match updater.stage() {
            Stage::Idle => ("idle", Progress::default(), None),
            Stage::Notice => ("notice", Progress::default(), None),
            Stage::Downloading(progress) => ("downloading", *progress, None),
            Stage::Paused(progress) => ("paused", *progress, None),
            Stage::Ready => ("ready", Progress::default(), None),
            Stage::Failed(err) => (
                "failed",
                Progress::default(),
                Some(sentence::update_text(err)),
            ),
            Stage::InstallFailed(_) => (
                "failed",
                Progress::default(),
                Some(Sentence::logged("error_update_install")),
            ),
            Stage::Unwritable(_) => (
                "failed",
                Progress::default(),
                Some(Sentence::new("error_update_disk")),
            ),
        };
        let waiting = updater.waiting().map(|wait| match wait {
            Wait::Room => "room",
            Wait::Metered => "metered",
        });
        UpdateView {
            stage,
            version: release.map(|release| release.version.clone()),
            url: release.map_or_else(|| shared::RELEASES_PAGE.to_owned(), |r| r.url.clone()),
            current: CURRENT,
            percent: progress.percent(),
            total_bytes: progress.total_bytes,
            error,
            waiting,
            room_open: updater.room_open(),
            can_install: updater.can_restart(),
            auto: updater.auto(),
            enabled: state.enabled,
            checking: state.checking,
            last_check: state.last_check,
            check_error: state
                .check_error
                .as_ref()
                .map(|_| Sentence::new("error_update_network")),
        }
    }

    fn publish(&self, emit: &Emit) {
        emit(UiEvent::Update(self.view()));
    }

    fn apk_path(&self, state: &State) -> Option<String> {
        let release = state.updater.release()?;
        let dir = state.dir.as_ref()?;
        Some(
            dir.join(Package::AndroidApk.asset_name(&release.version))
                .to_string_lossy()
                .into_owned(),
        )
    }
}

pub fn gap_kind(gap: shared::ProtocolGap) -> (&'static str, u16, u16) {
    match gap {
        shared::ProtocolGap::ClientOlder { server, client } => ("client_older", server, client),
        shared::ProtocolGap::ServerOlder { server, client } => ("server_older", server, client),
    }
}

mod apk;
mod downloads;
mod settings;

#[cfg(test)]
use apk::apk_version;
use apk::remove_installed;
pub use apk::{DownloadError, download_apk, newest_apk};

#[cfg(test)]
mod tests;
