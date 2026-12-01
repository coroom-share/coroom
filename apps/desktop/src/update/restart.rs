use super::*;

#[derive(Debug)]
pub struct RoomGuard(#[allow(dead_code)] Option<std::fs::File>);

impl RoomGuard {
    pub fn hold() -> Self {
        Self(locks::try_shared(&downloads_dir().join(locks::ROOM)))
    }
}

pub(crate) static RESTART: AtomicBool = AtomicBool::new(false);

pub fn request_restart() {
    RESTART.store(true, Ordering::Release);
}

pub fn restart_requested() -> bool {
    RESTART.load(Ordering::Acquire)
}

pub(crate) enum RestartError {
    Busy,
    Failed {
        version: Option<String>,
        err: String,
    },
}

pub fn finish_restart() {
    if !restart_requested() {
        return;
    }
    match channel() {
        Channel::Package(Package::WindowsZip) => {
            let err = match restart_zip() {
                Ok(()) => return,
                Err(RestartError::Busy) => {
                    "another coroom from this folder is open; the new version is used the next time you open coroom with no other one open"
                        .to_owned()
                }
                Err(RestartError::Failed { version, err }) => {
                    if let Some(version) = version {
                        block_install(&version, &err);
                    }
                    if let Some(dir) = exe_dir() {
                        zip::discard_staged(&dir);
                    }
                    err
                }
            };
            tracing::warn!(error = %err, "could not open the new version");
            note_install_failure(&err);
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).spawn();
            }
        }
        #[cfg(target_os = "linux")]
        Channel::Flatpak => {
            if let Err(err) = flatpak::spawn(true) {
                tracing::warn!(error = %err, "could not open the new version");
                note_install_failure(&err);
                if let Err(err) = flatpak::spawn(false) {
                    tracing::warn!(error = %err, "could not open coroom again");
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn restart_zip() -> Result<(), RestartError> {
    let failed = |err: String| RestartError::Failed { version: None, err };
    let exe = std::env::current_exe().map_err(|err| failed(err.to_string()))?;
    let dir = exe
        .parent()
        .ok_or_else(|| failed("the folder coroom is in is unknown".to_owned()))?
        .to_path_buf();
    locks::release_instance();
    let Some(install) = locks::wait_exclusive(&dir.join(locks::INSTALL), STARTUP_LOCK_WAIT) else {
        return Err(RestartError::Busy);
    };
    let Some(alone) = locks::try_exclusive(&dir.join(locks::INSTANCE)) else {
        return Err(RestartError::Busy);
    };
    let Some(version) = zip::staged_version(&dir) else {
        return Err(failed("no version is prepared".to_owned()));
    };
    zip::apply_staged(&dir).map_err(|err| RestartError::Failed {
        version: Some(version),
        err,
    })?;
    drop(alone);
    drop(install);
    std::process::Command::new(&exe)
        .spawn()
        .map(|_| ())
        .map_err(|err| failed(format!("could not open the new version: {err}")))
}

pub fn on_startup() -> Option<i32> {
    if channel() != Channel::Package(Package::WindowsZip) {
        return None;
    }
    let dir = exe_dir()?;
    if disabled_by_env() {
        locks::hold_instance(&dir);
        return None;
    }
    let relaunch = {
        let install = locks::wait_exclusive(&dir.join(locks::INSTALL), STARTUP_LOCK_WAIT);
        let alone = install
            .as_ref()
            .and_then(|_| locks::try_exclusive(&dir.join(locks::INSTANCE)));
        let relaunch = alone.as_ref().is_some_and(|_| install_at_startup(&dir));
        drop(alone);
        locks::hold_instance(&dir);
        relaunch
    };
    if !relaunch {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    match std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .status()
    {
        Ok(status) => Some(status.code().unwrap_or(1)),
        Err(err) => {
            tracing::warn!(error = %err, "could not open the new version");
            None
        }
    }
}

pub(crate) fn install_at_startup(dir: &Path) -> bool {
    let Some(current) = coroom_session::update::Version::parse(CURRENT) else {
        return false;
    };
    let newer = |version: &str| {
        coroom_session::update::Version::parse(version).is_some_and(|v| v > current)
    };
    let mut relaunch = false;
    match zip::recover(dir) {
        zip::Recovery::Nothing => {}
        zip::Recovery::Finished(version) => relaunch = newer(&version),
        zip::Recovery::RolledBack { version, err } => {
            tracing::warn!(error = %err, "a half-done install was undone");
            block_install(&version, &err);
        }
    }
    let Some(staged) = zip::staged_version(dir) else {
        return relaunch;
    };
    if !newer(&staged) {
        zip::discard_staged(dir);
        return relaunch;
    }
    match zip::apply_staged(dir) {
        Ok(()) => true,
        Err(err) => {
            tracing::warn!(error = %err, "could not install the prepared version");
            zip::discard_staged(dir);
            block_install(&staged, &err);
            relaunch
        }
    }
}
