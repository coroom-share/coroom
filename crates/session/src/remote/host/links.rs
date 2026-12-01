use std::collections::BTreeMap;
use std::sync::Arc;

use coroom_codec::{Codec, VideoFormat};
use coroom_transport::media::MediaSender;
use coroom_transport::quic::ControlSender;
use coroom_transport::{Path, PeerConnection};

use crate::GuestId;

pub(super) struct GuestLink {
    pub(super) sender: Arc<MediaSender>,
    pub(super) control: ControlSender,
    pub(super) video: VideoState,
    pub(super) announced: Option<(Codec, VideoFormat)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VideoState {
    On,
    Paused,
    Resuming,
    AwaitingKeyframe,
}

pub(super) struct Target {
    pub(super) sender: Arc<MediaSender>,
    pub(super) controls: Vec<ControlSender>,
}

#[derive(Default)]
pub(crate) struct Links {
    pub(super) guests: BTreeMap<GuestId, GuestLink>,
}

impl Links {
    pub(super) fn targets(&self) -> Vec<Target> {
        self.guests
            .values()
            .filter(|link| link.video == VideoState::On)
            .map(|link| Target {
                sender: Arc::clone(&link.sender),
                controls: vec![link.control.clone()],
            })
            .collect()
    }

    pub(super) fn connected(&self) -> usize {
        self.guests.len()
    }

    pub(super) fn watching(&self) -> usize {
        self.guests
            .values()
            .filter(|link| link.video != VideoState::Paused)
            .count()
    }

    pub(super) fn admit_on_keyframe(&mut self) {
        for link in self.guests.values_mut() {
            if link.video == VideoState::AwaitingKeyframe {
                link.video = VideoState::On;
            }
        }
    }

    pub(super) fn contains(&self, guest: GuestId) -> bool {
        self.guests.contains_key(&guest)
    }

    pub(super) fn watches(&self, guest: GuestId) -> bool {
        self.guests
            .get(&guest)
            .is_some_and(|link| link.video != VideoState::Paused)
    }

    pub(super) fn misses_video(&self, guest: GuestId) -> bool {
        self.guests
            .get(&guest)
            .is_some_and(|link| link.video != VideoState::On)
    }

    pub(super) fn controls(&self) -> Vec<ControlSender> {
        self.guests
            .values()
            .map(|link| link.control.clone())
            .collect()
    }

    pub(super) fn guest_controls(&self) -> Vec<(GuestId, ControlSender)> {
        self.guests
            .iter()
            .map(|(guest, link)| (*guest, link.control.clone()))
            .collect()
    }

    pub(super) fn senders(&self) -> Vec<Arc<MediaSender>> {
        self.guests
            .values()
            .map(|link| Arc::clone(&link.sender))
            .collect()
    }

    pub(super) fn connections(&self) -> Vec<PeerConnection> {
        self.guests
            .values()
            .map(|link| link.sender.connection().clone())
            .collect()
    }

    pub(super) fn min_target(&self) -> Option<u32> {
        self.guests
            .values()
            .filter(|link| link.video == VideoState::On)
            .map(|link| link.sender.encoder_target_kbps())
            .min()
    }

    pub(super) fn status(&self) -> Vec<LinkStatus> {
        self.guests
            .iter()
            .map(|(guest, link)| {
                let conn = link.sender.connection();
                LinkStatus {
                    guest: *guest,
                    path: conn.path(),
                    remote: conn.remote_address(),
                    rtt_ms: conn.rtt().as_secs_f64() * 1000.0,
                    target_kbps: Some(link.sender.target_kbps()),
                }
            })
            .collect()
    }
}

pub(super) struct LinkStatus {
    pub(super) guest: GuestId,
    pub(super) path: Path,
    pub(super) remote: std::net::SocketAddr,
    pub(super) rtt_ms: f64,
    pub(super) target_kbps: Option<u32>,
}
