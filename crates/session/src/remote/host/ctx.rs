use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use coroom_codec::{Backend, Codec, EncoderSet, VideoFormat};
use coroom_transport::connect::{RelayInfo, virtual_addr};
use coroom_transport::crypto::sframe::MediaKey;
use coroom_transport::media::{MediaSender, MediaSenderConfig};
use coroom_transport::proto::control::{ControlMessage, Hello};
use coroom_transport::quic::ControlSender;
use coroom_transport::rate::RateConfig;
use coroom_transport::relay::{BindingState, RelayBinding};
use coroom_transport::signal::SignalSender;
use coroom_transport::{Endpoint, Path};
use tracing::debug;

use super::frame_interval;
use super::gate::KeyframeGate;
use super::links::Links;
use super::relay_video_max_kbps;
use super::sound::AudioInfo;
use crate::GuestId;
use crate::loopback::{EncodeControl, LoopbackConfig};
use crate::remote::input::HostInput;
use crate::remote::negotiate::GuestCapabilities;
use crate::remote::{Core, RemoteConfig, SessionEvent, lock};

pub(super) type PendingEpoch = (u64, Vec<(u32, MediaKey)>);

pub(super) struct HostCtx {
    pub(super) core: Arc<Core>,
    pub(super) config: RemoteConfig,
    pub(super) video: std::sync::Mutex<LoopbackConfig>,
    pub(super) endpoint: Endpoint,
    pub(super) signal: SignalSender,
    pub(super) links: Arc<std::sync::Mutex<Links>>,
    pub(super) encode: Arc<EncodeControl>,
    pub(super) gate: Arc<KeyframeGate>,
    pub(super) pending: std::sync::Mutex<Option<PendingEpoch>>,
    pub(super) relay_info: std::sync::Mutex<Option<RelayInfo>>,
    pub(super) relay_binding: std::sync::Mutex<Option<RelayBinding>>,
    pub(super) hello: Hello,
    pub(super) encoders: std::sync::Mutex<EncoderSet>,
    pub(super) max_kbps: AtomicU32,
    pub(super) format_note: std::sync::Mutex<Option<String>>,
    pub(super) guest_caps: std::sync::Mutex<BTreeMap<GuestId, GuestCapabilities>>,
    pub(super) current: tokio::sync::Mutex<Option<(Codec, Backend, VideoFormat)>>,
    pub(super) input: Arc<HostInput>,
    pub(super) audio_info: AudioInfo,
    pub(super) announced_sharing: std::sync::Mutex<bool>,
    pub(super) moving: std::sync::Mutex<Option<ControlMessage>>,
    pub(super) encoder_trouble: std::sync::Mutex<super::restart::EncoderTrouble>,
}

impl HostCtx {
    pub(super) fn relay_unavailable(&self, problem: crate::remote::RelayProblem) {
        lock(&self.relay_info).take();
        lock(&self.relay_binding).take();
        self.core.emit(SessionEvent::RelayUnavailable(problem));
    }

    pub(super) fn relay_addr(&self, guest: GuestId) -> Option<std::net::SocketAddr> {
        lock(&self.relay_binding)
            .as_ref()
            .filter(|binding| matches!(binding.state(), BindingState::Bound { .. }))
            .map(|_| virtual_addr(guest.0))
    }

    pub(super) fn video(&self) -> LoopbackConfig {
        *lock(&self.video)
    }

    pub(super) fn stream_size(&self) -> (u32, u32) {
        let video = self.video();
        match self.core.shared.captured_size() {
            Some(captured) => video.stream_size(captured),
            None => (video.width, video.height),
        }
    }

    pub(super) fn broadcast(&self, message: &ControlMessage) {
        for (_, control) in lock(&self.links).guest_controls() {
            let _ = control.send(message);
        }
    }

    pub(super) fn announce_sharing(&self) {
        let mut announced = lock(&self.announced_sharing);
        self.announce_sharing_locked(&mut announced);
    }

    fn announce_sharing_locked(&self, announced: &mut bool) -> bool {
        let active = self.core.shared.sharing();
        if *announced != active {
            *announced = active;
            debug!(active, "sharing something or not anymore");
            self.broadcast(&ControlMessage::Sharing { active });
        }
        active
    }

    pub(super) fn send_sharing(&self, control: &ControlSender) {
        let mut announced = lock(&self.announced_sharing);
        let active = self.announce_sharing_locked(&mut announced);
        let _ = control.send(&ControlMessage::Sharing { active });
    }

    pub(super) fn announce_frame_size(&self, (width, height): (u32, u32)) {
        self.broadcast(&ControlMessage::HostFrameSize { width, height });
    }

    pub(super) fn sender_config(&self) -> MediaSenderConfig {
        let max = self.max_kbps.load(Ordering::Acquire).max(1);
        MediaSenderConfig {
            frame_interval: frame_interval(self.video().fps),
            rate: RateConfig {
                min_kbps: crate::remote::min_kbps(max),
                max_kbps: max,
                start_kbps: crate::remote::start_kbps(max),
            },
            pacing: self.config.pacing,
        }
    }

    pub(super) fn relay_cap_kbps(&self) -> u32 {
        lock(&self.relay_info)
            .as_ref()
            .map_or(0, |relay| relay.max_kbps)
    }

    pub(super) fn relay_max_kbps(&self, max: u32) -> u32 {
        relay_video_max_kbps(max, self.relay_cap_kbps())
    }

    pub(super) fn link_max_kbps(&self, sender: &MediaSender, max: u32) -> u32 {
        match sender.connection().path() {
            Path::Direct => max,
            Path::Relayed => self.relay_max_kbps(max),
        }
    }

    pub(super) fn install_pending(&self) {
        let pending = lock(&self.pending).take();
        if let Some((epoch, keys)) = pending {
            self.install(epoch, &keys);
        }
    }

    pub(super) fn install(&self, epoch: u64, keys: &[(u32, MediaKey)]) {
        if self.core.install_epoch(epoch, keys) {
            for sender in lock(&self.links).senders() {
                sender.set_epoch_hint(epoch as u16);
            }
        }
    }

    pub(super) fn update_active(&self) {
        let watching = lock(&self.links).watching();
        self.encode.active.store(watching > 0, Ordering::Release);
    }

    pub(super) fn is_member(&self, guest: GuestId) -> bool {
        lock(&self.core.guests).contains_key(&guest)
    }
}
