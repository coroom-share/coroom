use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::Duration;

use coroom_capture::{CaptureError, CapturedFrame, Capturer};
use coroom_codec::{CodecError, DEFAULT_SLICES, Decoder, Encoder, EncoderConfig, RawFrame};
use coroom_transport::loopback::UdpLoopback;
use crossbeam_channel::bounded;

use super::transfer::{recv_loop, send_loop};
use super::{
    CHANNEL_CAPACITY, Compressed, FrameSink, LoopbackConfig, PipelineError, Shared, capture_loop,
    decode_loop, encode_loop, present_loop, spawn_stage, video_label,
};
use crate::latency::{LatencyLedger, LatencySummary};

type StageBody = Box<dyn FnOnce(&Shared, &LatencyLedger) -> Result<(), PipelineError> + Send>;

#[derive(Debug)]
pub struct LoopbackPipeline {
    shared: Arc<Shared>,
    ledger: Arc<LatencyLedger>,
    threads: Vec<(&'static str, JoinHandle<()>)>,
}

impl LoopbackPipeline {
    pub fn start(
        mut capturer: Box<dyn Capturer>,
        mut encoder: Box<dyn Encoder>,
        decoder: Box<dyn Decoder>,
        sink: Box<dyn FrameSink>,
        ledger: Arc<LatencyLedger>,
        config: LoopbackConfig,
    ) -> Result<Self, PipelineError> {
        encoder
            .configure(&EncoderConfig {
                codec: encoder.codec(),
                width: config.width,
                height: config.height,
                fps: config.fps,
                bitrate_kbps: config.bitrate_kbps,
                slices: DEFAULT_SLICES,
                format: config.wanted_format(),
            })
            .map_err(PipelineError::Codec)?;
        if decoder.codec() != encoder.codec() {
            return Err(PipelineError::Codec(CodecError::Unsupported(format!(
                "the encoder produces {} and the decoder accepts {}",
                encoder.codec(),
                decoder.codec()
            ))));
        }
        ledger.set_video(video_label(Some(encoder.as_ref()), Some(decoder.as_ref())));
        let target = capturer
            .targets()
            .map_err(PipelineError::Capture)?
            .into_iter()
            .next()
            .ok_or_else(|| {
                PipelineError::Capture(CaptureError::Unsupported("nothing to capture".into()))
            })?;
        capturer.set_gpu_frames(config.gpu_frames(&encoder.gpu_input()));
        capturer.set_options(config.capture_options());
        capturer.start(&target).map_err(PipelineError::Capture)?;
        let (sender, receiver) = UdpLoopback::new().map_err(|err| {
            capturer.stop();
            PipelineError::Transport(err.to_string())
        })?;

        let (raw_tx, raw_rx) = bounded::<CapturedFrame>(CHANNEL_CAPACITY);
        let (enc_tx, enc_rx) = bounded::<Compressed>(CHANNEL_CAPACITY);
        let (rcv_tx, rcv_rx) = bounded::<Compressed>(CHANNEL_CAPACITY);
        let (dec_tx, dec_rx) = bounded::<RawFrame>(CHANNEL_CAPACITY);
        let (raw_evict, rcv_evict, dec_evict) = (raw_rx.clone(), rcv_rx.clone(), dec_rx.clone());
        let frames = config.frames;
        let stages: [(&'static str, StageBody); 6] = [
            (
                "capture",
                Box::new(move |s, l| capture_loop(capturer, raw_tx, raw_evict, s, l)),
            ),
            (
                "encode",
                Box::new(move |s, l| encode_loop(Some(encoder), raw_rx, enc_tx, s, l, None)),
            ),
            (
                "send",
                Box::new(move |s, l| send_loop(sender, enc_rx, s, l)),
            ),
            (
                "recv",
                Box::new(move |s, l| recv_loop(receiver, rcv_tx, rcv_evict, s, l)),
            ),
            (
                "decode",
                Box::new(move |s, l| {
                    decode_loop(Some(decoder), rcv_rx, dec_tx, dec_evict, s, l, None)
                }),
            ),
            (
                "present",
                Box::new(move |s, l| present_loop(sink, dec_rx, frames, s, l)),
            ),
        ];

        let mut pipeline = Self {
            shared: Arc::new(Shared::default()),
            ledger,
            threads: Vec::with_capacity(stages.len()),
        };
        for (name, body) in stages {
            let (shared, ledger) = (Arc::clone(&pipeline.shared), Arc::clone(&pipeline.ledger));
            let handle = spawn_stage(&pipeline.shared, name, move || body(&shared, &ledger))?;
            pipeline.threads.push((name, handle));
        }
        Ok(pipeline)
    }

    pub fn ledger(&self) -> &Arc<LatencyLedger> {
        &self.ledger
    }

    pub fn is_finished(&self) -> bool {
        self.shared.is_finished()
    }

    pub fn wait(&self, timeout: Duration) -> bool {
        self.shared.wait(timeout)
    }

    pub fn failure(&self) -> Option<PipelineError> {
        self.shared.failure()
    }

    pub fn stop(mut self) -> LatencySummary {
        self.join_all();
        self.ledger.summary()
    }

    fn join_all(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        for (name, handle) in self.threads.drain(..) {
            if handle.join().is_err() {
                self.shared
                    .finish(Some(PipelineError::Thread(format!("`{name}` panicked"))));
            }
        }
        self.shared.finish(None);
    }
}

impl Drop for LoopbackPipeline {
    fn drop(&mut self) {
        if !self.threads.is_empty() {
            self.join_all();
        }
    }
}
