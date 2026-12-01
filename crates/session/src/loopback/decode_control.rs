use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use coroom_codec::{Codec, CodecError, Decoder, DecoderBackend, DecoderSet, VideoFormat};
use tracing::warn;

pub(crate) type DecoderOpener = Box<
    dyn Fn(&DecoderSet, Codec, VideoFormat) -> Result<Box<dyn Decoder>, CodecError> + Send + Sync,
>;

pub(crate) struct DecodeControl {
    pub(crate) set: DecoderSet,
    wanted: Mutex<Option<(Codec, VideoFormat)>>,
    pub(crate) accept: (bool, bool),
    pub(crate) can_host: bool,
    excluded: Mutex<Vec<(Codec, DecoderBackend)>>,
    renegotiate: AtomicBool,
    opener: DecoderOpener,
    software_only: AtomicBool,
    reopen: AtomicBool,
}

impl fmt::Debug for DecodeControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecodeControl")
            .field("set", &self.set)
            .field("wanted", &self.wanted())
            .field("accept", &self.accept)
            .field("excluded", &self.excluded())
            .finish_non_exhaustive()
    }
}

impl DecodeControl {
    pub(crate) fn new(set: DecoderSet) -> Self {
        Self {
            set,
            wanted: Mutex::new(None),
            accept: (false, false),
            can_host: true,
            excluded: Mutex::new(Vec::new()),
            renegotiate: AtomicBool::new(false),
            opener: Box::new(|set, codec, format| set.open_format(codec, format)),
            software_only: AtomicBool::new(false),
            reopen: AtomicBool::new(false),
        }
    }

    pub(crate) fn set_software_only(&self, on: bool) {
        if self.software_only.swap(on, Ordering::AcqRel) != on {
            self.reopen.store(true, Ordering::Release);
            self.renegotiate.store(true, Ordering::Release);
        }
    }

    pub(crate) fn restart(&self) {
        self.reopen.store(true, Ordering::Release);
    }

    pub(crate) fn take_pending(&self) {
        self.reopen.store(false, Ordering::Release);
        self.renegotiate.store(false, Ordering::Release);
    }

    pub(super) fn take_reopen(&self) -> bool {
        self.reopen.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn accepting(mut self, yuv444: bool, hdr: bool) -> Self {
        self.accept = (yuv444, hdr);
        self
    }

    pub(crate) fn hosting(mut self, can_host: bool) -> Self {
        self.can_host = can_host;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_opener(mut self, opener: DecoderOpener) -> Self {
        self.opener = opener;
        self
    }

    pub(crate) fn request(&self, codec: Codec, format: VideoFormat) {
        *self.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Some((codec, format));
    }

    pub(crate) fn wanted(&self) -> Option<(Codec, VideoFormat)> {
        *self.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn excluded(&self) -> Vec<(Codec, DecoderBackend)> {
        self.excluded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn usable(&self) -> DecoderSet {
        let usable = self.set.without(&self.excluded());
        if !self.software_only.load(Ordering::Acquire) {
            return usable;
        }
        let software = usable.clone().only_backend(Some(DecoderBackend::Software));
        if software.is_empty() {
            usable
        } else {
            software
        }
    }

    pub(super) fn open(
        &self,
        codec: Codec,
        format: VideoFormat,
    ) -> Result<Box<dyn Decoder>, CodecError> {
        (self.opener)(&self.usable(), codec, format)
    }

    pub(crate) fn announces(&self, codec: Codec, format: VideoFormat) -> bool {
        let usable = self.usable();
        usable.available().iter().any(|&(c, _)| c == codec)
            && crate::remote::GuestCapabilities::from_decoders(
                &usable,
                self.accept.0,
                self.accept.1,
            )
            .accepts(codec, format)
    }

    pub(super) fn exclude(&self, codec: Codec, backend: DecoderBackend) {
        let mut excluded = self.excluded.lock().unwrap_or_else(PoisonError::into_inner);
        if !excluded.contains(&(codec, backend)) {
            excluded.push((codec, backend));
        }
    }

    pub(super) fn give_up_codec(&self, codec: Codec, announced: bool) {
        if !announced {
            warn!(%codec, "received a codec or format that was not announced; announcing again");
            self.renegotiate.store(true, Ordering::Release);
            return;
        }
        for &(c, backend) in self.set.available() {
            if c == codec {
                self.exclude(c, backend);
            }
        }
        if self.usable().is_empty() {
            warn!("no decoder worked; trying all of them again");
            self.excluded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
        }
        self.renegotiate.store(true, Ordering::Release);
    }

    pub(crate) fn take_renegotiation(&self) -> bool {
        self.renegotiate.swap(false, Ordering::AcqRel)
    }
}
