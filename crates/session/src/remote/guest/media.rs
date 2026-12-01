mod frame;
mod silent;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::PeerConnection;
use coroom_transport::crypto::FrameDecryptor;
use coroom_transport::media::MediaReceiver;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::quic::ControlSender;
use crossbeam_channel::{Receiver, Sender};
use tracing::debug;

use super::super::negotiate::GuestCapabilities;
use super::super::{Core, lock};
use super::silent_video::SilentVideo;
use super::watch::{MediaWatchdog, Resumed, VideoWatch, WATCH_PERIOD};
use super::{FrameQueue, KEYFRAME_REQUEST_PERIOD};
use crate::SessionError;
use crate::loopback::{Compressed, DecodeControl};
use crate::stats::bump;

pub(super) fn capabilities(decode: &DecodeControl) -> GuestCapabilities {
    let (yuv444, hdr) = decode.accept;
    GuestCapabilities {
        can_host: decode.can_host,
        ..GuestCapabilities::from_decoders(&decode.usable(), yuv444, hdr)
    }
}

struct Media<'a> {
    core: &'a Arc<Core>,
    connection: &'a PeerConnection,
    receiver: &'a MediaReceiver,
    control: &'a ControlSender,
    frames: &'a Sender<Compressed>,
    evict: &'a Receiver<Compressed>,
    decode: &'a DecodeControl,
    decryptor: FrameDecryptor,
    last_id: Option<u64>,
    dropped_seen: u64,
    last_request: Option<Instant>,
    watchdog: MediaWatchdog,
    last_group: u32,
    watch: VideoWatch,
    resumed: Option<Resumed>,
    silent: SilentVideo,
    stall: silent::StallNotice<'a>,
}

pub(super) async fn media_loop(
    core: &Arc<Core>,
    connection: &PeerConnection,
    receiver: &MediaReceiver,
    control: &ControlSender,
    (frames, evict): &FrameQueue,
    decode: &DecodeControl,
) -> Result<(), SessionError> {
    let mut media = Media {
        core,
        connection,
        receiver,
        control,
        frames,
        evict,
        decode,
        decryptor: core.ring.decryptor(),
        last_id: None,
        dropped_seen: 0,
        last_request: None,
        watchdog: MediaWatchdog::new(Instant::now(), connection.datagrams_received()),
        last_group: 0,
        watch: VideoWatch::new(core.shared.counters.decoded.load(Ordering::Relaxed)),
        resumed: None,
        silent: SilentVideo::new(Instant::now()),
        stall: silent::StallNotice { core, shown: false },
    };
    let mut tick = tokio::time::interval(WATCH_PERIOD);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let paused = media.refresh();
        let received = tokio::select! {
            frame = receiver.recv_frame() => Some(frame),
            _ = tick.tick() => None,
        };
        let Some(frame) = received else {
            media.on_tick(paused)?;
            continue;
        };
        let frame = frame.map_err(|err| {
            SessionError::Network(format!("lost the connection to the host: {err}"))
        })?;
        if media.on_frame(frame, paused)?.is_break() {
            return Ok(());
        }
    }
}

impl Media<'_> {
    fn refresh(&mut self) -> bool {
        let core = self.core;
        if let Some(at) = lock(&core.video_resumed).take() {
            self.resumed = Some(Resumed::new(at));
            self.watch = VideoWatch::new(core.shared.counters.decoded.load(Ordering::Relaxed));
        }
        let paused = core.video_paused.load(Ordering::Acquire);
        if paused
            || self
                .resumed
                .as_ref()
                .is_some_and(|resume| resume.decoded(&core.ledger))
        {
            self.resumed = None;
        }
        paused
    }

    fn on_tick(&mut self, paused: bool) -> Result<(), SessionError> {
        if self.decode.take_renegotiation() {
            let caps = capabilities(self.decode);
            debug!(?caps, "announcing the capabilities again");
            let _ = self.control.send(&caps.to_message());
        }
        let now = Instant::now();
        let codec_known = self.decode.wanted().is_some();
        if let Some(silence) = self.watchdog.dead(
            now,
            self.connection.datagrams_received(),
            self.receiver.last_pong(),
            codec_known,
        ) {
            return Err(SessionError::Network(format!(
                "no data from the host for {:.1} s",
                silence.as_secs_f64()
            )));
        }
        self.probe_silent_video(now, paused, codec_known);
        if paused {
            return Ok(());
        }
        let shared = &self.core.shared;
        if self.watch.stalled(
            now,
            shared.counters.decoded.load(Ordering::Relaxed),
            codec_known,
        ) {
            shared.request_keyframe();
        }
        self.request_keyframe(self.last_group);
        Ok(())
    }

    fn request_keyframe(&mut self, group: u32) {
        let shared = &self.core.shared;
        let rtt = self.receiver.clock_rtt().unwrap_or_default();
        let period = KEYFRAME_REQUEST_PERIOD.max(rtt * 2);
        if self.last_request.is_some_and(|at| at.elapsed() < period) {
            return;
        }
        if shared.take_keyframe_request() {
            self.receiver
                .send_control(&ControlMessage::KeyframeRequest { group });
            bump(&shared.counters.keyframe_requests);
            self.last_request = Some(Instant::now());
        }
    }
}
