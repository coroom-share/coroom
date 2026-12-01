use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use coroom_transport::TransportError;
use sha2::{Digest, Sha256};

use super::{Asset, UpdateError};

mod fetch;

use fetch::{Fetch, fetch};

const RANGE_RETRIES: usize = 1;

#[derive(Debug, Default)]
pub struct DownloadControl {
    paused: AtomicBool,
    wake: tokio::sync::Notify,
}

impl DownloadControl {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
        self.wake.notify_waiters();
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub async fn wait_paused(&self) {
        loop {
            let woken = self.wake.notified();
            tokio::pin!(woken);
            woken.as_mut().enable();
            if self.is_paused() {
                return;
            }
            woken.await;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Downloaded {
    Done(PathBuf),
    Paused { done: u64, total: u64 },
}

pub fn sha256_file(path: &Path) -> std::io::Result<[u8; 32]> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hasher.finalize().into())
}

pub fn verify_sha256(path: &Path, expected: &[u8; 32], name: &str) -> Result<(), String> {
    let actual =
        sha256_file(path).map_err(|err| format!("could not read {}: {err}", path.display()))?;
    if &actual == expected {
        Ok(())
    } else {
        Err(format!(
            "the SHA-256 of {name} does not match the one GitHub publishes; the download was discarded"
        ))
    }
}

pub fn part_name(asset: &Asset, sha256: &[u8; 32]) -> String {
    let short: String = sha256[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{}.{short}.part", asset.name)
}

fn remove_others(dir: &Path, keep: &[&Path]) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ours = entry.file_name().to_string_lossy().starts_with("coroom-");
        if ours && path.is_file() && !keep.contains(&path.as_path()) {
            let _ = fs::remove_file(&path);
        }
    }
}

fn network(err: &TransportError) -> UpdateError {
    UpdateError::Network(match err {
        TransportError::Timeout(_) => "GitHub did not respond in time".to_owned(),
        err => format!("could not download: {err}"),
    })
}

pub fn download(
    asset: &Asset,
    dir: &Path,
    user_agent: &str,
    control: &DownloadControl,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Downloaded, UpdateError> {
    let expected = asset.sha256.ok_or_else(|| {
        UpdateError::Damaged(format!(
            "GitHub does not publish the SHA-256 of {}; it is not installed without it",
            asset.name
        ))
    })?;
    if asset.name.contains(['/', '\\']) || asset.name.starts_with('.') {
        return Err(UpdateError::Damaged(format!(
            "invalid package name: {}",
            asset.name
        )));
    }
    fs::create_dir_all(dir)
        .map_err(|err| UpdateError::Disk(format!("could not create {}: {err}", dir.display())))?;
    let done_path = dir.join(&asset.name);
    let part_path = dir.join(part_name(asset, &expected));
    remove_others(dir, &[&done_path, &part_path]);
    if done_path.exists() {
        if verify_sha256(&done_path, &expected, &asset.name).is_ok() {
            progress(asset.size, asset.size);
            return Ok(Downloaded::Done(done_path));
        }
        let _ = fs::remove_file(&done_path);
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| UpdateError::Other(format!("could not set up the network: {err}")))?;
    let total = asset.size;
    let headers = [("user-agent", user_agent.to_owned())];
    let mut retries = RANGE_RETRIES;
    loop {
        let mut from = fs::metadata(&part_path).map_or(0, |meta| meta.len());
        if from > total {
            from = 0;
        }
        if from < total || total == 0 {
            match fetch(
                &runtime, asset, &part_path, from, &headers, control, progress,
            )? {
                Fetch::Finished => {}
                Fetch::Paused(done) => return Ok(Downloaded::Paused { done, total }),
                Fetch::RangeRefused if retries > 0 => {
                    retries -= 1;
                    let _ = fs::remove_file(&part_path);
                    continue;
                }
                Fetch::RangeRefused => {
                    let _ = fs::remove_file(&part_path);
                    return Err(UpdateError::Network(format!(
                        "the GitHub server did not deliver {} in full",
                        asset.name
                    )));
                }
            }
        }
        let size = fs::metadata(&part_path).map_or(0, |meta| meta.len());
        if size != total {
            let _ = fs::remove_file(&part_path);
            return Err(UpdateError::Damaged(format!(
                "{} arrived with {size} bytes and GitHub says {total}; it was discarded",
                asset.name
            )));
        }
        if let Err(err) = verify_sha256(&part_path, &expected, &asset.name) {
            let _ = fs::remove_file(&part_path);
            return Err(UpdateError::Damaged(err));
        }
        fs::rename(&part_path, &done_path).map_err(|err| {
            UpdateError::Disk(format!("could not save {}: {err}", done_path.display()))
        })?;
        return Ok(Downloaded::Done(done_path));
    }
}
