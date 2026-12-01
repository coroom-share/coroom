use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coroom_audio::codec::{OpusDecoder, OpusEncoder, Profile};
use coroom_audio::jitter::{JitterBuffer, JitterStats, Pop};
use coroom_audio::mix::Mixer;
use coroom_audio::synthetic::{CaptureSink, ToneSource};
use coroom_audio::{
    AudioConfig, AudioFormat, AudioSink, AudioSource, DEVICE_LATENCY, FRAME_DURATION,
    MAX_FRAME_SAMPLES,
};

use super::{FRAMES, WARMUP};

struct Packet {
    seq: u32,
    capture_us: u32,
    arrived: Instant,
    len: usize,
    data: [u8; 1500],
}

#[derive(Clone, Copy)]
pub struct Sample {
    pub captured: Instant,
    pub arrived: Instant,
    pub decided: Instant,
    pub played: Instant,
}

pub type Heard = Arc<Mutex<Vec<Sample>>>;

pub struct Run {
    pub samples: Vec<Sample>,
    pub capture_late: Duration,
    pub device_late: Duration,
    pub device_underruns: u64,
    pub jitter: JitterStats,
}

fn note_late(max: &AtomicU64, late: Duration) {
    max.fetch_max(late.as_micros() as u64, Ordering::Relaxed);
}

pub fn measure(phase: Duration) -> Run {
    let origin = Instant::now();
    let (tx, rx) = mpsc::sync_channel::<Packet>(64);
    let capture_late = Arc::new(AtomicU64::new(0));
    let capture = {
        let late = Arc::clone(&capture_late);
        std::thread::spawn(move || {
            let _ = coroom_audio::realtime::promote_current_thread();
            let mut source = ToneSource::new(440.0, 2);
            source.start(&AudioConfig::game()).expect("source");
            let mut encoder = OpusEncoder::new(Profile::Game).expect("encoder");
            let mut frame = Vec::with_capacity(MAX_FRAME_SAMPLES);
            for seq in 0..FRAMES {
                let captured = source.read(&mut frame).expect("frame");
                if seq as usize >= WARMUP {
                    let ready = captured.captured_at + FRAME_DURATION;
                    note_late(&late, Instant::now().saturating_duration_since(ready));
                }
                let mut packet = Packet {
                    seq,
                    capture_us: captured.captured_at.duration_since(origin).as_micros() as u32,
                    arrived: captured.captured_at,
                    len: 0,
                    data: [0; 1500],
                };
                packet.len = encoder
                    .encode(&frame[..captured.samples], &mut packet.data)
                    .expect("encode");
                packet.arrived = Instant::now();
                if tx.send(packet).is_err() {
                    break;
                }
            }
        })
    };

    let heard: Heard = Arc::default();
    let jitter_stats: Arc<Mutex<JitterStats>> = Arc::default();
    let device_late = Arc::new(AtomicU64::new(0));
    let mut sink = CaptureSink::new(2);
    let recording = sink.recording();
    let mut jitter = JitterBuffer::new();
    let mut game = OpusDecoder::new(Profile::Game).expect("decoder");
    let mut voice = OpusDecoder::new(Profile::Voice).expect("voice decoder");
    let mut mixer = Mixer::new(2);
    let mut pcm = [0i16; MAX_FRAME_SAMPLES * 2];
    let mut voice_pcm = [0i16; MAX_FRAME_SAMPLES];
    let device = Arc::clone(&heard);
    let stats = Arc::clone(&jitter_stats);
    let late = Arc::clone(&device_late);
    let mut promoted = false;
    let mut pops = 0usize;
    std::thread::sleep(phase);
    let render = Box::new(move |out: &mut [i16], played_at: Instant| {
        let promoting = !promoted;
        if promoting {
            promoted = true;
            let _ = coroom_audio::realtime::promote_current_thread();
        }
        while let Ok(packet) = rx.try_recv() {
            let flags = if packet.seq == FRAMES - 1 {
                coroom_audio::jitter::DTX
            } else {
                0
            };
            jitter.push(
                packet.seq,
                packet.capture_us,
                flags,
                &packet.data[..packet.len],
                packet.arrived,
            );
        }
        mixer.begin();
        let decided = Instant::now();
        pops += 1;
        if !promoting && pops > WARMUP {
            note_late(
                &late,
                decided.saturating_duration_since(played_at - DEVICE_LATENCY),
            );
        }
        let frame = match jitter.pop(decided) {
            Pop::Frame(frame) => {
                let samples = game
                    .decode_frames(Some(frame.data), 1, &mut pcm)
                    .expect("decode");
                mixer.add(0, &pcm[..samples], 2);
                Some((
                    origin + Duration::from_micros(u64::from(frame.capture_us)),
                    frame.arrived,
                ))
            }
            Pop::Plc(_) => {
                let samples = game.decode(None, &mut pcm).expect("PLC");
                mixer.add(0, &pcm[..samples], 2);
                None
            }
            Pop::Wait => None,
        };
        if let Ok(samples) = voice.decode(None, &mut voice_pcm) {
            mixer.add(1, &voice_pcm[..samples], 1);
        }
        mixer.finish(out);
        *stats.lock().expect("counters") = jitter.stats();
        if let Some((captured, arrived)) = frame {
            device.lock().expect("measurements").push(Sample {
                captured,
                arrived,
                decided,
                played: played_at,
            });
        }
    });
    sink.start_pull(
        &AudioConfig {
            format: AudioFormat::GAME,
            device: None,
            latency: DEVICE_LATENCY,
        },
        render,
    )
    .expect("device");
    capture.join().expect("capture");
    std::thread::sleep(FRAME_DURATION * 10);
    sink.stop();
    let samples = heard.lock().expect("measurements").clone();
    Run {
        samples,
        capture_late: Duration::from_micros(capture_late.load(Ordering::Relaxed)),
        device_late: Duration::from_micros(device_late.load(Ordering::Relaxed)),
        device_underruns: recording.lock().expect("recording").underruns,
        jitter: *jitter_stats.lock().expect("counters"),
    }
}
