use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use coroom_session::update::{Downloaded, Package, Release};
use serde::{Deserialize, Serialize};

use super::{DownloadControl, Failure, Progress, ReportKind, locks};

mod extract;
pub use extract::*;

mod journal;
pub use journal::*;

mod swap;
pub use swap::*;

mod recover;
pub use recover::*;

pub const STAGING: &str = ".coroom-update";

pub const STAGED_MARKER: &str = ".coroom-update.version";

pub const JOURNAL: &str = ".coroom-update.journal";

pub const PORTABLE_MARKER: &str = "README.txt";

pub const EXE_IN_ZIP: &str = "coroom.exe";

pub const OLD_SUFFIX: &str = ".old";

const RENAME_PROBE: &str = ".coroom-probe";

pub fn is_portable() -> bool {
    !cfg!(debug_assertions)
        && super::exe_dir().is_some_and(|dir| dir.join(PORTABLE_MARKER).is_file())
}

pub fn check_writable(dir: &Path, exe_name: &str) -> Result<(), String> {
    let folder = || dir.display().to_string();
    let probe = dir.join(format!(".coroom-write-{}", std::process::id()));
    fs::write(&probe, b"").map_err(|_| folder())?;
    let _ = fs::remove_file(&probe);
    let exe = dir.join(exe_name);
    if !exe.is_file() {
        return Ok(());
    }
    let moved = dir.join(format!("{exe_name}{RENAME_PROBE}"));
    fs::rename(&exe, &moved).map_err(|_| folder())?;
    if fs::rename(&moved, &exe).is_err() && fs::rename(&moved, &exe).is_err() {
        tracing::error!("could not give the executable its name back");
        return Err(folder());
    }
    Ok(())
}

fn undo_rename_probe(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(original) = name.strip_suffix(RENAME_PROBE) {
            let original = dir.join(original);
            if !original.exists() {
                let _ = fs::rename(entry.path(), original);
            }
        }
    }
}

pub fn entry_path(name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    if name.ends_with('/') || name.starts_with('/') || name.contains(':') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            part => out.push(part),
        }
    }
    let normal = out
        .components()
        .all(|component| matches!(component, Component::Normal(_)));
    (normal && out.components().next().is_some()).then_some(out)
}

fn write_durably(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    {
        let mut file = fs::File::create(&temp)?;
        io::Write::write_all(&mut file, contents)?;
        file.sync_all()?;
    }
    fs::rename(&temp, path)
}

pub fn stage(zip: &Path, dir: &Path, version: &str, exe_name: &str) -> Result<(), String> {
    discard_staged(dir);
    let staging = dir.join(STAGING);
    extract(zip, &staging)?;
    if !exe_name.eq_ignore_ascii_case(EXE_IN_ZIP) {
        fs::rename(staging.join(EXE_IN_ZIP), staging.join(exe_name))
            .map_err(|err| format!("could not prepare the new version: {err}"))?;
    }
    write_durably(&dir.join(STAGED_MARKER), version.as_bytes())
        .map_err(|err| format!("could not prepare the new version: {err}"))
}

pub fn staged_version(dir: &Path) -> Option<String> {
    let version = fs::read_to_string(dir.join(STAGED_MARKER)).ok()?;
    let version = version.trim().to_owned();
    (!version.is_empty() && dir.join(STAGING).is_dir()).then_some(version)
}

pub fn discard_staged(dir: &Path) {
    let _ = fs::remove_file(dir.join(STAGED_MARKER));
    let _ = fs::remove_dir_all(dir.join(STAGING));
}

pub fn apply_staged(dir: &Path) -> Result<(), String> {
    let version = staged_version(dir).unwrap_or_default();
    swap_in_version(dir, &dir.join(STAGING), &version, &mut |from, to| {
        fs::rename(from, to)
    })?;
    discard_staged(dir);
    Ok(())
}
