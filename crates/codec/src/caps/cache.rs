use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Capabilities;
use crate::{Backend, Codec, DecoderBackend};

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct CachedProbe {
    fingerprint: String,
    encoders: Vec<(String, String)>,
    decoders: Vec<(String, String)>,
    ffmpeg_version: Option<String>,
    ffmpeg_dir: Option<String>,
    rejected: Vec<String>,
    unavailable: Vec<String>,
    #[serde(default)]
    decoders_444: Vec<(String, String)>,
}

fn ids<B: Copy>(list: &[(Codec, B)], id: fn(B) -> &'static str) -> Vec<(String, String)> {
    list.iter()
        .map(|&(codec, backend)| (codec.id().to_owned(), id(backend).to_owned()))
        .collect()
}

fn parse<B>(list: &[(String, String)], from_id: fn(&str) -> Option<B>) -> Option<Vec<(Codec, B)>> {
    list.iter()
        .map(|(codec, backend)| Some((Codec::from_id(codec)?, from_id(backend)?)))
        .collect()
}

impl CachedProbe {
    fn new(fingerprint: String, caps: &Capabilities) -> Self {
        Self {
            fingerprint,
            encoders: ids(&caps.encoders, Backend::id),
            decoders: ids(&caps.decoders, DecoderBackend::id),
            ffmpeg_version: caps.ffmpeg_version.clone(),
            ffmpeg_dir: caps.ffmpeg_dir.clone(),
            rejected: caps.rejected.clone(),
            unavailable: caps.unavailable.clone(),
            decoders_444: ids(&caps.decoders_444, DecoderBackend::id),
        }
    }

    fn capabilities(&self) -> Option<Capabilities> {
        let encoders = parse(&self.encoders, Backend::from_id)?;
        let decoders = parse(&self.decoders, DecoderBackend::from_id)?;
        let decoders_444 = parse(&self.decoders_444, DecoderBackend::from_id)?;
        Some(Capabilities {
            decoders_444,
            ffmpeg_version: self.ffmpeg_version.clone(),
            ffmpeg_dir: self.ffmpeg_dir.clone(),
            rejected: self.rejected.clone(),
            unavailable: self.unavailable.clone(),
            ..Capabilities::with(encoders, decoders)
        })
    }
}

#[cfg_attr(not(feature = "ffmpeg"), allow(dead_code))]
pub(crate) fn to_wire(caps: &Capabilities) -> String {
    serde_json::to_string(&CachedProbe::new(String::new(), caps)).unwrap_or_default()
}

#[cfg_attr(not(feature = "ffmpeg"), allow(dead_code))]
pub(crate) fn from_wire(text: &str) -> Option<Capabilities> {
    serde_json::from_str::<CachedProbe>(text)
        .ok()?
        .capabilities()
}

pub(super) const CACHED_PROBES: usize = 4;

pub(super) fn read_cache(path: &Path) -> Vec<CachedProbe> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(super) fn load_cached(path: &Path, fingerprint: &str) -> Option<Capabilities> {
    read_cache(path)
        .iter()
        .find(|cached| cached.fingerprint == fingerprint)?
        .capabilities()
}

fn store_cached(path: &Path, fingerprint: String, caps: &Capabilities) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut probes = read_cache(path);
    probes.retain(|cached| cached.fingerprint != fingerprint);
    probes.insert(0, CachedProbe::new(fingerprint, caps));
    probes.truncate(CACHED_PROBES);
    write_cache(path, &probes)
}

fn write_cache(path: &Path, probes: &[CachedProbe]) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(probes).map_err(std::io::Error::other)?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, json)?;
    std::fs::rename(&temporary, path)
}

fn lock_cache(path: &Path) -> Option<std::fs::File> {
    let parent = path.parent()?;
    std::fs::create_dir_all(parent).ok()?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("json.lock"))
        .ok()?;
    file.lock().ok()?;
    Some(file)
}

pub(super) fn forget_cached(path: &Path, fingerprint: &str) -> std::io::Result<()> {
    let _lock = lock_cache(path);
    let mut probes = read_cache(path);
    let before = probes.len();
    probes.retain(|cached| cached.fingerprint != fingerprint);
    if probes.len() == before {
        return Ok(());
    }
    write_cache(path, &probes)
}

pub(super) fn cached_or_probe(
    path: &Path,
    fingerprint: &str,
    probe: impl FnOnce() -> (Capabilities, bool),
) -> (Capabilities, bool) {
    if let Some(caps) = load_cached(path, fingerprint) {
        return (caps, true);
    }
    let lock = lock_cache(path);
    if let Some(caps) = load_cached(path, fingerprint) {
        return (caps, true);
    }
    let (caps, complete) = probe();
    if complete {
        let _ = store_cached(path, fingerprint.to_owned(), &caps);
    }
    drop(lock);
    (caps, false)
}
