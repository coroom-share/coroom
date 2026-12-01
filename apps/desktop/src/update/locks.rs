use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

pub const INSTANCE: &str = ".coroom-instance.lock";
pub const INSTALL: &str = ".coroom-update.lock";
pub const DOWNLOAD: &str = "download.lock";
pub const ROOM: &str = "room.lock";

fn open(path: &Path) -> Option<File> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .ok()
}

pub fn try_exclusive(path: &Path) -> Option<File> {
    let file = open(path)?;
    file.try_lock().ok().map(|()| file)
}

pub fn try_shared(path: &Path) -> Option<File> {
    let file = open(path)?;
    file.try_lock_shared().ok().map(|()| file)
}

pub fn wait_exclusive(path: &Path, within: Duration) -> Option<File> {
    let deadline = Instant::now() + within;
    loop {
        if let Some(file) = try_exclusive(path) {
            return Some(file);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

pub fn held_elsewhere(path: &Path) -> bool {
    let Some(file) = open(path) else {
        return false;
    };
    matches!(file.try_lock(), Err(TryLockError::WouldBlock))
}

static INSTANCE_LOCK: Mutex<Option<File>> = Mutex::new(None);

pub fn hold_instance(dir: &Path) {
    let file = try_shared(&dir.join(INSTANCE));
    *INSTANCE_LOCK.lock().unwrap_or_else(PoisonError::into_inner) = file;
}

pub fn release_instance() {
    INSTANCE_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
}
