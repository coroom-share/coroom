use std::path::PathBuf;
use std::sync::OnceLock;

use crate::color::{Chroma, VideoFormat};
use crate::{Backend, Codec, DecoderBackend};

mod cache;
mod table;
#[cfg(test)]
mod tests;

#[cfg_attr(not(feature = "ffmpeg"), allow(unused_imports))]
pub(crate) use cache::{from_wire, to_wire};

pub fn encoder_supports(codec: Codec, backend: Backend, format: VideoFormat) -> bool {
    if format.is_hdr() && format.chroma == Chroma::Yuv444 {
        return false;
    }
    if format.is_default() {
        return true;
    }
    match format.chroma {
        Chroma::Yuv444 => matches!(
            (backend, codec),
            (Backend::Nvenc, Codec::H264 | Codec::Hevc) | (Backend::VulkanVideo, _)
        ),
        Chroma::Yuv420 => match backend {
            Backend::Software => codec == Codec::Av1,
            _ => codec != Codec::H264,
        },
    }
}

pub fn decoder_supports(codec: Codec, backend: DecoderBackend, format: VideoFormat) -> bool {
    if format.is_hdr() && format.chroma == Chroma::Yuv444 {
        return false;
    }
    if format.is_default() {
        return true;
    }
    if codec == Codec::H264 {
        return false;
    }
    match (format.chroma, backend) {
        (_, DecoderBackend::Software) | (Chroma::Yuv420, _) => true,
        (Chroma::Yuv444, _) => PROBED
            .get()
            .is_some_and(|caps| caps.decoders_444.contains(&(codec, backend))),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub encoders: Vec<(Codec, Backend)>,
    pub decoders: Vec<(Codec, DecoderBackend)>,
    pub ffmpeg_version: Option<String>,
    pub ffmpeg_dir: Option<String>,
    pub rejected: Vec<String>,
    pub unavailable: Vec<String>,
    pub decoders_444: Vec<(Codec, DecoderBackend)>,
}

static PROBED: OnceLock<Capabilities> = OnceLock::new();

static CACHE_FILE: OnceLock<PathBuf> = OnceLock::new();

static FROM_CACHE: OnceLock<bool> = OnceLock::new();

fn fingerprint() -> Option<String> {
    #[cfg(feature = "ffmpeg")]
    {
        crate::ffmpeg::fingerprint::current()
    }
    #[cfg(not(feature = "ffmpeg"))]
    {
        None
    }
}

fn sort_by<B: Ord + Copy, K: Ord>(entries: &mut Vec<(Codec, B)>, key: impl Fn(B) -> K) {
    let rank = |codec: Codec| Codec::PREFERENCE.iter().position(|c| *c == codec);
    entries.sort_by_key(|&(codec, backend)| (rank(codec), key(backend)));
    entries.dedup();
}

impl Capabilities {
    pub fn probe() -> Capabilities {
        PROBED
            .get_or_init(|| {
                let cache = CACHE_FILE
                    .get()
                    .and_then(|path| Some((path, fingerprint()?)));
                let (caps, from_cache) = match &cache {
                    Some((path, fingerprint)) => {
                        cache::cached_or_probe(path, fingerprint, Self::run_probe)
                    }
                    None => (Self::run_probe().0, false),
                };
                let _ = FROM_CACHE.set(from_cache);
                caps
            })
            .clone()
    }

    pub fn use_cache_file(path: PathBuf) {
        let _ = CACHE_FILE.set(path);
    }

    pub fn forget_cache() {
        if let Some(path) = CACHE_FILE.get()
            && let Some(fingerprint) = fingerprint()
        {
            let _ = cache::forget_cached(path, &fingerprint);
        }
    }

    pub fn is_probed() -> bool {
        PROBED.get().is_some()
    }

    pub fn from_cache() -> Option<bool> {
        FROM_CACHE.get().copied()
    }

    fn run_probe() -> (Capabilities, bool) {
        #[cfg(feature = "ffmpeg")]
        match crate::ffmpeg::probe_child::isolated_probe() {
            Some(Ok(caps)) => return (caps, true),
            Some(Err(reason)) => {
                let mut caps = Self::openh264_only();
                caps.unavailable.push(reason);
                return (caps, false);
            }
            None => {}
        }
        (Self::probe_in_process(), true)
    }

    pub(crate) fn probe_in_process() -> Capabilities {
        let mut caps = Self::openh264_only();
        #[cfg(feature = "ffmpeg")]
        {
            let probed = crate::ffmpeg::probe::probe();
            caps.encoders.extend(probed.encoders);
            caps.decoders.extend(probed.decoders);
            caps.rejected = probed.rejected;
            caps.unavailable = probed.unavailable;
            caps.decoders_444 = probed.decoders_444;
            caps.ffmpeg_version = Some(crate::ffmpeg::version());
            caps.ffmpeg_dir = Some(crate::ffmpeg::library_dir());
        }
        sort_by(&mut caps.encoders, Backend::encoder_rank);
        sort_by(&mut caps.decoders, |backend| backend);
        caps
    }

    pub fn openh264_only() -> Capabilities {
        Capabilities {
            encoders: vec![(Codec::H264, Backend::Software)],
            decoders: vec![(Codec::H264, DecoderBackend::Software)],
            ..Self::with(Vec::new(), Vec::new())
        }
    }

    pub fn with(
        mut encoders: Vec<(Codec, Backend)>,
        mut decoders: Vec<(Codec, DecoderBackend)>,
    ) -> Capabilities {
        sort_by(&mut encoders, Backend::encoder_rank);
        sort_by(&mut decoders, |backend| backend);
        Capabilities {
            encoders,
            decoders,
            ffmpeg_version: None,
            ffmpeg_dir: None,
            rejected: Vec::new(),
            unavailable: Vec::new(),
            decoders_444: Vec::new(),
        }
    }

    pub fn has_hardware(&self) -> bool {
        self.encoders.iter().any(|(_, b)| b.is_hardware())
            || self.decoders.iter().any(|(_, b)| b.is_hardware())
    }
}
