use std::sync::Arc;
use std::sync::atomic::Ordering;

use coroom_audio::AudioFormat;
use coroom_transport::media::MediaSender;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::Track;
use coroom_transport::quic::{ControlSender, ControlStream};
use coroom_transport::{Path, PeerConnection};
use tracing::debug;

use super::blob::blob_reader;
use super::codec::renegotiate;
use super::control::{control_datagrams, control_reader};
use super::ctx::HostCtx;
use super::links::{GuestLink, VideoState};
use super::permissions_message;
use super::probe::probe_link;
use super::voice::voice_reader;
use crate::GuestId;
use crate::remote::input::Job;
use crate::remote::negotiate::GuestCapabilities;
use crate::remote::{CAPABILITIES_TIMEOUT, SessionEvent, lock};

impl HostCtx {
    fn after_attach(
        self: &Arc<Self>,
        guest: GuestId,
        path: Path,
        remote: std::net::SocketAddr,
        control: &ControlSender,
    ) {
        self.update_active();
        let kbps = self.encode.bitrate_kbps.load(Ordering::Acquire);
        let _ = control.send(&ControlMessage::TargetBitrate { kbps });
        let permissions = lock(&self.core.guests).get_mut(&guest).map(|status| {
            status.path = Some(path);
            status.remote = Some(remote);
            status.permissions
        });
        if let Some(permissions) = permissions {
            self.input.job(Job::Permissions { guest, permissions });
            let _ = control.send(&permissions_message(permissions));
        }
        let (width, height) = self.stream_size();
        let _ = control.send(&ControlMessage::HostFrameSize { width, height });
        self.send_sharing(control);
        for (track, format, config) in [
            (Track::Audio, AudioFormat::GAME, self.audio_info.game),
            (Track::Voice, AudioFormat::VOICE, self.audio_info.voice),
        ] {
            if let Some((bitrate, frame_ms)) = config {
                let _ = control.send(&ControlMessage::AudioConfig {
                    track,
                    sample_rate: format.sample_rate_hz,
                    channels: format.channels as u8,
                    frame_ms,
                    bitrate,
                });
            }
        }
        if let Some(permissions) = permissions {
            let _ = control.send(&ControlMessage::VoicePermission {
                allowed: permissions.voice,
            });
        }
        for who in self.core.audio.talkers() {
            if who != guest.0 {
                let _ = control.send(&ControlMessage::VoiceState {
                    guest: who,
                    speaking: true,
                });
            }
        }
        self.send_chat_history(guest, control);
        if let Some(moving) = lock(&self.moving).clone() {
            let _ = control.send(&moving);
        }
        self.core.emit(SessionEvent::GuestConnected {
            guest,
            path,
            remote,
        });
        self.broadcast_members();
        let ctx = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(CAPABILITIES_TIMEOUT).await;
            let missing =
                lock(&ctx.links).contains(guest) && !lock(&ctx.guest_caps).contains_key(&guest);
            if missing {
                tracing::warn!(
                    guest = guest.0,
                    secs = CAPABILITIES_TIMEOUT.as_secs(),
                    "the guest did not say what it decodes in time; using H.264"
                );
                lock(&ctx.guest_caps).insert(guest, GuestCapabilities::h264_fallback());
                renegotiate(&ctx, Some(guest)).await;
            }
        });
    }

    pub(super) fn detach(&self, guest: GuestId, sender: &Arc<MediaSender>) {
        {
            let mut links = lock(&self.links);
            if links
                .guests
                .get(&guest)
                .is_some_and(|link| Arc::ptr_eq(&link.sender, sender))
            {
                links.guests.remove(&guest);
            }
        }
        if let Some(status) = lock(&self.core.guests).get_mut(&guest) {
            status.path = None;
            status.rtt_ms = None;
            status.target_kbps = None;
            status.video_paused = false;
            status.gamepad = None;
            status.gamepad_problem = None;
        }
        lock(&self.guest_caps).remove(&guest);
        self.voice_state(guest, false);
        self.input.job(Job::GuestGone(guest));
        self.update_active();
    }
}

pub(super) fn attach(
    ctx: &Arc<HostCtx>,
    guest: GuestId,
    connection: PeerConnection,
    control: ControlStream,
) {
    let (reply, receiver, _hello) = control.split();
    let sender = Arc::new(MediaSender::with_clock_origin(
        connection.clone(),
        ctx.sender_config(),
        ctx.core.clock_origin,
    ));
    if connection.path() == Path::Relayed {
        let max = ctx.max_kbps.load(Ordering::Acquire);
        let relay_max = ctx.relay_max_kbps(max);
        if relay_max < max {
            debug!(
                guest = guest.0,
                kbps = relay_max,
                "the relay limits this guest's video"
            );
            sender.set_max_kbps(relay_max);
        }
    }
    ctx.input
        .spawn_readers(&ctx.core, &connection, Some(guest), &sender);
    voice_reader(ctx, connection.clone(), guest);
    blob_reader(ctx, guest, connection.clone());
    tokio::spawn(control_datagrams(
        Arc::clone(ctx),
        guest,
        connection.clone(),
        Arc::clone(&sender),
    ));
    ctx.install_pending();
    sender.set_epoch_hint(ctx.core.epoch.load(Ordering::Acquire) as u16);
    lock(&ctx.links).guests.insert(
        guest,
        GuestLink {
            sender: Arc::clone(&sender),
            control: reply.clone(),
            video: VideoState::On,
            announced: None,
        },
    );
    ctx.after_attach(
        guest,
        connection.path(),
        connection.remote_address(),
        &reply,
    );
    tokio::spawn(probe_link(Arc::clone(ctx), guest, Arc::clone(&sender)));
    tokio::spawn(control_reader(
        Arc::clone(ctx),
        guest,
        receiver,
        sender,
        reply,
    ));
}
