use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use coroom_transport::crypto::sha256;
use coroom_transport::proto::api::{AVATAR_MAX_BYTES, avatar_version};

static TEMPORARY: AtomicU64 = AtomicU64::new(0);

fn matches_version(png: &[u8], version: u64) -> bool {
    png.len() <= AVATAR_MAX_BYTES && avatar_version(&sha256(png)) == version
}

#[derive(Debug, Clone)]
pub struct AvatarCache {
    dir: PathBuf,
}

impl AvatarCache {
    pub fn in_data_dir(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("avatars"),
        }
    }

    pub fn path(&self, user: u64, version: u64) -> PathBuf {
        self.dir.join(format!("{user}-{version}.png"))
    }

    pub fn get_or_fetch(
        &self,
        user: u64,
        version: u64,
        fetch: impl FnOnce() -> Result<Option<Vec<u8>>, String>,
    ) -> Result<Option<PathBuf>, String> {
        let path = self.path(user, version);
        if let Ok(bytes) = std::fs::read(&path) {
            if matches_version(&bytes, version) {
                return Ok(Some(path));
            }
            tracing::debug!(user, version, "cached avatar is corrupt; deleting it");
            let _ = std::fs::remove_file(&path);
        }
        let Some(png) = fetch()? else {
            self.forget(user, None);
            return Ok(None);
        };
        if png.len() > AVATAR_MAX_BYTES {
            return Err("the avatar that arrived is too large".to_owned());
        }
        let actual = avatar_version(&sha256(&png));
        self.store(user, actual, &png)
            .map_err(|err| format!("could not save the avatar: {err}"))
            .map(Some)
    }

    fn store(&self, user: u64, version: u64, png: &[u8]) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(&self.dir)?;
        let path = self.path(user, version);
        let n = TEMPORARY.fetch_add(1, Ordering::Relaxed);
        let temporary = self.dir.join(format!(".{user}-{version}.{n}.part"));
        if let Err(err) = std::fs::write(&temporary, png) {
            let _ = std::fs::remove_file(&temporary);
            return Err(err);
        }
        if let Err(err) = std::fs::rename(&temporary, &path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(err);
        }
        self.forget(user, Some(version));
        Ok(path)
    }

    fn forget(&self, user: u64, keep: Option<u64>) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let prefix = format!("{user}-");
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(version) = name
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(".png"))
                .and_then(|version| version.parse::<u64>().ok())
            else {
                continue;
            };
            if Some(version) != keep {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests;
