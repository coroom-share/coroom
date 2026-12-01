use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{CalibrationResult, adapter_identity};
use crate::{Backend, EncoderConfig};

pub fn resolution_class(width: u32, height: u32) -> &'static str {
    match u64::from(width) * u64::from(height) {
        0..=921_600 => "720p",
        921_601..=2_073_600 => "1080p",
        2_073_601..=3_686_400 => "1440p",
        3_686_401..=8_294_400 => "2160p",
        _ => "larger",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalibrationKey {
    pub adapter: String,
    pub codec: String,
    pub resolution_class: String,
    pub pixel_format: String,
}

impl CalibrationKey {
    pub fn of(config: &EncoderConfig) -> Self {
        Self::with_adapter(adapter_identity(), config)
    }

    pub fn with_adapter(adapter: impl Into<String>, config: &EncoderConfig) -> Self {
        Self {
            adapter: adapter.into(),
            codec: config.codec.id().to_owned(),
            resolution_class: resolution_class(config.width, config.height).to_owned(),
            pixel_format: config.format.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedChoice {
    pub key: CalibrationKey,
    pub backend: String,
    pub p50_us: u64,
    pub p95_us: u64,
    pub kbit_s: u32,
    #[serde(default)]
    pub peak_ratio_milli: Option<u32>,
    pub timestamp: u64,
}

impl CachedChoice {
    pub fn backend(&self) -> Option<Backend> {
        Backend::from_id(&self.backend)
    }

    pub fn p95(&self) -> Duration {
        Duration::from_micros(self.p95_us)
    }

    pub fn p50(&self) -> Duration {
        Duration::from_micros(self.p50_us)
    }
}

#[derive(Debug)]
pub struct CalibrationCache {
    path: Option<PathBuf>,
    entries: Vec<CachedChoice>,
}

impl CalibrationCache {
    pub fn load(path: Option<&Path>) -> Self {
        let entries = path
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Vec<CachedChoice>>(&bytes).ok())
            .unwrap_or_default();
        Self {
            path: path.map(Path::to_path_buf),
            entries,
        }
    }

    pub fn lookup(&self, key: &CalibrationKey) -> Option<&CachedChoice> {
        self.entries
            .iter()
            .find(|entry| entry.key == *key && entry.peak_ratio_milli.is_some())
    }

    pub fn store(&mut self, choice: CachedChoice) -> std::io::Result<()> {
        self.entries.retain(|entry| entry.key != choice.key);
        self.entries.push(choice);
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(&self.entries)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        std::fs::write(path, json)
    }

    pub fn forget(&mut self, key: &CalibrationKey) {
        self.entries.retain(|entry| entry.key != *key);
    }

    pub fn entries(&self) -> &[CachedChoice] {
        &self.entries
    }
}

pub fn choice_from(key: CalibrationKey, result: &CalibrationResult) -> CachedChoice {
    CachedChoice {
        key,
        backend: result.backend.id().to_owned(),
        p50_us: u64::try_from(result.p50.as_micros()).unwrap_or(u64::MAX),
        p95_us: u64::try_from(result.p95.as_micros()).unwrap_or(u64::MAX),
        kbit_s: result.kbit_s,
        peak_ratio_milli: Some(result.peak_ratio_milli),
        timestamp: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    }
}
