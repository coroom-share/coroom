use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub use coroom_session::update::{
    Channel, Command, DownloadControl, Failure, HomeNotice, NoticeOnly, Package, Progress,
    ProtocolGap, RELEASES_PAGE, REPOSITORY, Release, Stage, UpdateError, Updater, Wait, check, due,
    protocol_gap, unix_now,
};

mod error_text;
mod notes;
pub use error_text::{install_text, update_text};
pub use notes::*;

mod restart;
pub use restart::*;

mod worker;
pub use worker::*;

mod job;
use job::*;

mod open;
pub use open::*;

pub const DISABLE_ENV: &str = "COROOM_NO_UPDATE_CHECK";

pub const INTERVAL_CHOICES: [u32; 2] = [24, 168];

const CURRENT: &str = env!("CARGO_PKG_VERSION");

const STARTUP_LOCK_WAIT: Duration = Duration::from_secs(5);

const ROOM_POLL: Duration = Duration::from_secs(2);

pub fn disabled_by_env() -> bool {
    std::env::var_os(DISABLE_ENV).is_some_and(|value| value != "0" && !value.is_empty())
}

pub fn channel() -> Channel {
    #[cfg(target_os = "windows")]
    {
        if windows_package::is_msix() {
            return Channel::Notice(NoticeOnly::Msix);
        }
        if zip::is_portable() {
            return Channel::Package(Package::WindowsZip);
        }
    }
    #[cfg(target_os = "linux")]
    {
        if crate::portal::in_flatpak() {
            return Channel::Flatpak;
        }
    }
    Channel::Notice(NoticeOnly::Unpackaged)
}

pub fn downloads_dir() -> PathBuf {
    crate::remote::default_data_dir().join("updates")
}

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}

fn exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| zip::EXE_IN_ZIP.to_owned())
}

#[cfg(target_os = "windows")]
mod windows_package;

pub mod locks;

#[cfg(target_os = "linux")]
mod flatpak;

pub mod zip;

#[cfg(test)]
mod tests;
