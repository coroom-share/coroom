use std::sync::Arc;
use std::time::Instant;

use coroom_audio::processing::RenderFeed;
use coroom_audio::sync::AvSync;
use coroom_audio::{AudioConfig, AudioError, AudioSink};
use crossbeam_channel::Receiver;
use tracing::debug;

use super::super::Core;
use super::housekeeper::Housekeeper;
use super::links::{DeviceStats, links};
use super::output::{play_pull, play_push};
use super::playout::Playout;
use super::{AudioControl, AudioIssue, DeviceSwitchError, Packet, report};

pub(crate) struct Player {
    pub(crate) sink: Box<dyn AudioSink>,
    pub(crate) control: AudioControl,
    pub(crate) render: Option<RenderFeed>,
    pub(crate) av_sync: bool,
}

pub(crate) fn play_loop(
    core: &Arc<Core>,
    player: Player,
    packets: Receiver<Packet>,
    to_local: impl Fn(u32) -> Option<Instant> + Send + Sync + 'static,
) {
    let Player {
        mut sink,
        control,
        render,
        av_sync,
    } = player;
    let format = sink.format();
    let config = AudioConfig {
        format,
        device: None,
        latency: coroom_audio::DEVICE_LATENCY,
    };
    control.set_speaker_format(Some(format));
    let (links, housekeeper_links) = links();
    let housekeeper = Housekeeper {
        core: Arc::clone(core),
        control: control.clone(),
        links: housekeeper_links,
        av_sync,
        last_video: 0,
        last_status: None,
        device: Arc::new(DeviceStats::default()),
    };
    housekeeper.refill();
    let speaker_control = control.clone();
    let mut playout = Playout::new(
        control,
        render,
        packets,
        Box::new(to_local),
        format.channels,
        links,
    );
    playout.av = av_sync.then(AvSync::new);
    let closed = Arc::clone(&playout.closed);
    let frame_len = coroom_audio::SAMPLES_PER_CHANNEL * usize::from(format.channels);
    if sink.supports_pull() {
        play_pull(core, &mut sink, &config, playout, housekeeper, &closed);
    } else {
        play_push(core, &mut sink, &config, playout, housekeeper, frame_len);
    }
    speaker_control.set_speaker_format(None);
}

pub(super) fn swap_speaker(
    core: &Core,
    control: &AudioControl,
    sink: &mut Box<dyn AudioSink>,
    live: &mut bool,
    mut restart: impl FnMut(&mut dyn AudioSink) -> Result<(), AudioError>,
) {
    let Some((mut next, reply)) = control.inner.new_speaker.take() else {
        return;
    };
    if next.supports_pull() != sink.supports_pull() {
        let _ = reply.try_send(Err(DeviceSwitchError::Incompatible));
        return;
    }
    if *live {
        sink.stop();
    }
    match restart(next.as_mut()) {
        Ok(()) => {
            debug!(output = %next.describe(), "output switched while running");
            *sink = next;
            *live = true;
            let _ = reply.try_send(Ok(()));
            super::fallback::device_adopted(core, control, true);
        }
        Err(err) => {
            let _ = reply.try_send(Err(DeviceSwitchError::Open(err)));
            if *live && let Err(err) = restart(sink.as_mut()) {
                report(core, AudioIssue::SpeakerLost(err));
                *live = false;
            }
        }
    }
}

pub(super) fn lose_speaker(
    core: &Core,
    control: &AudioControl,
    sink: &mut dyn AudioSink,
    live: &mut bool,
    err: AudioError,
) {
    report(core, AudioIssue::SpeakerLost(err));
    super::fallback::device_lost(core, control, true);
    sink.stop();
    *live = false;
}
