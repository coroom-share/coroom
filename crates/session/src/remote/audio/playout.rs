use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use coroom_audio::mix::Mixer;
use coroom_audio::processing::RenderFeed;
use coroom_audio::sync::AvSync;
use crossbeam_channel::{Receiver, TryRecvError};

use super::links::Links;
use super::stream::{Heard, Stream};
use super::{AudioControl, GAME_SOURCE, MAX_VOICES, Packet};
use crate::latency::AudioTrack;

pub(super) type ToLocal = dyn Fn(u32) -> Option<Instant> + Send + Sync;

pub(super) struct Playout {
    pub(super) control: AudioControl,
    pub(super) render: Option<RenderFeed>,
    pub(super) packets: Receiver<Packet>,
    pub(super) to_local: Box<ToLocal>,
    pub(super) anchor: Option<(u32, Instant, u32)>,
    pub(super) channels: u16,
    pub(super) mixer: Mixer,
    pub(super) game: Option<Stream>,
    pub(super) voices: Vec<Stream>,
    pub(super) heard: Vec<Heard>,
    pub(super) av: Option<AvSync>,
    pub(super) ticks: u32,
    pub(super) links: Links,
    pub(super) closed: Arc<AtomicBool>,
}

fn accept(links: &Links, packet: Packet, game: &mut Option<Stream>, voices: &mut Vec<Stream>) {
    let stream = match packet.track {
        AudioTrack::Game => {
            if game.is_none() {
                let Ok(mut stream) = links.spare_game.try_recv() else {
                    return;
                };
                stream.source = packet.source;
                *game = Some(stream);
            }
            game.as_mut()
        }
        AudioTrack::Voice => {
            if !voices.iter().any(|v| v.source == packet.source) {
                if voices.len() >= MAX_VOICES {
                    return;
                }
                let Ok(mut stream) = links.spare_voices.try_recv() else {
                    return;
                };
                stream.source = packet.source;
                voices.push(stream);
            }
            voices.iter_mut().find(|v| v.source == packet.source)
        }
    };
    if let Some(stream) = stream {
        stream.push(&packet);
    }
}

fn add(mixer: &mut Mixer, source: u32, gain: f32, stream: &Stream, offset: usize) {
    if mixer.gain(source) != gain {
        mixer.set_gain(source, gain);
    }
    let len = stream.frame_len();
    mixer.add(source, &stream.pcm[offset..offset + len], stream.channels);
}

impl Playout {
    pub(super) fn new(
        control: AudioControl,
        render: Option<RenderFeed>,
        packets: Receiver<Packet>,
        to_local: Box<ToLocal>,
        channels: u16,
        links: Links,
    ) -> Self {
        Self {
            control,
            render,
            packets,
            to_local,
            anchor: None,
            channels,
            mixer: Mixer::new(channels),
            game: None,
            voices: Vec::with_capacity(MAX_VOICES),
            heard: Vec::with_capacity(MAX_VOICES + 1),
            av: None,
            ticks: 0,
            links,
            closed: Arc::new(AtomicBool::new(false)),
        }
    }

    fn drain(&mut self, mut each: impl FnMut(&mut Self, Packet)) -> bool {
        loop {
            match self.packets.try_recv() {
                Ok(packet) => each(self, packet),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => {
                    self.closed.store(true, Ordering::Release);
                    return false;
                }
            }
        }
    }

    pub(super) fn fill(&mut self, out: &mut [i16], now: Instant) -> bool {
        let open = self.drain(|playout, packet| {
            accept(
                &playout.links,
                packet,
                &mut playout.game,
                &mut playout.voices,
            );
        });
        if !open {
            return false;
        }
        self.mixer.begin();
        self.heard.clear();
        let game_muted = self.control.game_muted();
        if let Some(stream) = &mut self.game
            && let Some((offset, info)) = stream.tick(now)
        {
            if !game_muted {
                let gain = self.control.game_gain();
                add(&mut self.mixer, GAME_SOURCE, gain, stream, offset);
            }
            self.heard.push(info);
        }
        for stream in &mut self.voices {
            if let Some((offset, info)) = stream.tick(now) {
                if self.control.voice_muted(stream.source) {
                    continue;
                }
                let gain = self.control.voice_gain(stream.source);
                add(&mut self.mixer, stream.source, gain, stream, offset);
                self.heard.push(info);
            }
        }
        self.mixer.finish(out);
        true
    }

    pub(super) fn discard(&mut self) -> bool {
        self.drain(|_, _| {})
    }
}
