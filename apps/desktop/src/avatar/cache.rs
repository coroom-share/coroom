use super::*;

pub const DISK_CACHE_MAX_FILES: usize = 400;

#[derive(Debug, Clone)]
pub struct DiskCache {
    dir: PathBuf,
}

impl DiskCache {
    pub fn in_data_dir(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("avatars"),
        }
    }

    pub(crate) fn path(&self, version: u64) -> PathBuf {
        self.dir.join(format!("{version:014x}.png"))
    }

    pub fn load(&self, version: u64) -> Option<Vec<u8>> {
        let path = self.path(version);
        let bytes = std::fs::read(&path).ok()?;
        if bytes.len() <= AVATAR_MAX_BYTES && matches_version(&bytes, version) {
            return Some(bytes);
        }
        tracing::debug!(version, "damaged cached avatar; deleting it");
        let _ = std::fs::remove_file(&path);
        None
    }

    pub fn store(&self, version: u64, png: &[u8]) -> std::io::Result<()> {
        if !matches_version(png, version) {
            return Err(std::io::Error::other("the avatar is not that version"));
        }
        std::fs::create_dir_all(&self.dir)?;
        let path = self.path(version);
        let temporary = path.with_extension("png.part");
        std::fs::write(&temporary, png)?;
        std::fs::rename(&temporary, &path)?;
        self.prune(DISK_CACHE_MAX_FILES);
        Ok(())
    }

    pub fn prune(&self, keep: usize) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "png"))
            .filter_map(|entry| {
                let modified = entry.metadata().ok()?.modified().ok()?;
                Some((modified, entry.path()))
            })
            .collect();
        if files.len() <= keep {
            return;
        }
        files.sort();
        let excess = files.len() - keep;
        for (_, path) in files.into_iter().take(excess) {
            let _ = std::fs::remove_file(path);
        }
    }
}
