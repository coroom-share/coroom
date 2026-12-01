use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use coroom_capture::{CapturedFrame, FramePixels};
use coroom_codec::{Codec, CodecError, EncodedSlice, Encoder, EncoderConfig, RawFrame};
use crossbeam_channel::{Receiver, Sender, bounded};

use crate::latency::LatencyLedger;
use crate::loopback::{CHANNEL_CAPACITY, Compressed, EncodeControl, Shared, encode_loop};

struct FakeEncoder {
    live: bool,
    bitrates: Arc<AtomicU32>,
    keyframes: Arc<Mutex<Vec<(u64, bool)>>>,
    keyframe: bool,
    gpu_import_failures: u32,
    broken: bool,
}

impl Encoder for FakeEncoder {
    fn codec(&self) -> Codec {
        Codec::H264
    }

    fn backend(&self) -> coroom_codec::Backend {
        coroom_codec::Backend::Software
    }

    fn configure(&mut self, _config: &EncoderConfig) -> Result<(), CodecError> {
        Ok(())
    }

    fn set_bitrate(&mut self, _bitrate_kbps: u32) -> Result<(), CodecError> {
        self.bitrates.fetch_add(1, Ordering::SeqCst);
        if !self.live {
            self.keyframe = true;
        }
        Ok(())
    }

    fn live_bitrate(&self) -> bool {
        self.live
    }

    fn request_keyframe(&mut self) {
        self.keyframe = true;
    }

    fn encode(&mut self, frame: &RawFrame) -> Result<Vec<EncodedSlice>, CodecError> {
        if self.broken {
            return Err(CodecError::Backend("the device was lost".into()));
        }
        if self.gpu_import_failures > 0 {
            self.gpu_import_failures -= 1;
            return Err(CodecError::GpuImport("test".into()));
        }
        let keyframe = std::mem::take(&mut self.keyframe);
        self.keyframes
            .lock()
            .unwrap()
            .push((frame.frame_id, keyframe));
        Ok(vec![EncodedSlice {
            frame_id: frame.frame_id,
            index: 0,
            count: 1,
            keyframe,
            data: vec![0; 16],
        }])
    }
}

pub(super) fn cpu_frame(frame_id: u64) -> CapturedFrame {
    CapturedFrame {
        frame_id,
        width: 4,
        height: 4,
        captured_at: Instant::now(),
        cursor: None,
        cursor_shape: None,
        pixels: FramePixels::Bgra {
            data: vec![0; 64],
            stride: 16,
        },
        cpu_copies: 0,
    }
}

pub(super) fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

pub(super) struct EncodeHarness {
    pub(super) shared: Arc<Shared>,
    pub(super) control: Arc<EncodeControl>,
    pub(super) frames: Sender<CapturedFrame>,
    bitrates: Arc<AtomicU32>,
    pub(super) encoded: Arc<Mutex<Vec<(u64, bool)>>>,
    thread: JoinHandle<()>,
    _out: Receiver<Compressed>,
}

impl EncodeHarness {
    pub(super) fn start(live: bool, kbps: u32) -> Self {
        Self::start_with(live, kbps, 0)
    }

    pub(super) fn start_with(live: bool, kbps: u32, gpu_import_failures: u32) -> Self {
        Self::start_full(live, kbps, gpu_import_failures, false)
    }

    pub(super) fn start_broken() -> Self {
        Self::start_full(true, 10_000, 0, true)
    }

    pub(super) fn replace_working(&self) {
        self.control.replace(Box::new(FakeEncoder {
            live: true,
            bitrates: Arc::clone(&self.bitrates),
            keyframes: Arc::clone(&self.encoded),
            keyframe: true,
            gpu_import_failures: 0,
            broken: false,
        }));
    }

    fn start_full(live: bool, kbps: u32, gpu_import_failures: u32, broken: bool) -> Self {
        let shared = Arc::new(Shared::default());
        let control = Arc::new(EncodeControl::new(kbps));
        control.active.store(true, Ordering::SeqCst);
        let bitrates = Arc::new(AtomicU32::new(0));
        let encoded = Arc::new(Mutex::new(Vec::new()));
        let encoder = FakeEncoder {
            live,
            bitrates: Arc::clone(&bitrates),
            keyframes: Arc::clone(&encoded),
            keyframe: true,
            gpu_import_failures,
            broken,
        };
        let (frames, rx) = bounded::<CapturedFrame>(CHANNEL_CAPACITY);
        let (tx, out) = bounded::<Compressed>(4096);
        let thread = {
            let (shared, control) = (Arc::clone(&shared), Arc::clone(&control));
            thread::spawn(move || {
                let ledger = LatencyLedger::new();
                encode_loop(
                    Some(Box::new(encoder)),
                    rx,
                    tx,
                    &shared,
                    &ledger,
                    Some(&control),
                )
                .unwrap();
            })
        };
        Self {
            shared,
            control,
            frames,
            bitrates,
            encoded,
            thread,
            _out: out,
        }
    }

    pub(super) fn wait_encoded(&self, frame_id: u64, times: usize) {
        wait_until(&format!("frame {frame_id} encoded {times} times"), || {
            let encoded = self.encoded.lock().unwrap();
            encoded.iter().filter(|(id, _)| *id == frame_id).count() >= times
        });
    }

    pub(super) fn stop(self) -> (u32, Vec<(u64, bool)>) {
        self.shared.stop.store(true, Ordering::SeqCst);
        drop(self.frames);
        self.thread.join().unwrap();
        let encoded = self.encoded.lock().unwrap().clone();
        (self.bitrates.load(Ordering::SeqCst), encoded)
    }
}
