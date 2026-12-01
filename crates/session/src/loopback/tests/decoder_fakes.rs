use std::sync::{Arc, Mutex};

use coroom_codec::{
    Codec, CodecError, Decoder, DecoderBackend, DecoderSet, EncodedSlice, PixelFormat, RawFrame,
};
use crossbeam_channel::bounded;

use crate::latency::LatencyLedger;
use crate::loopback::decode_control::DecoderOpener;
use crate::loopback::{Compressed, DecodeControl, Shared, decode_loop};

struct FakeDecoder {
    codec: Codec,
    backend: DecoderBackend,
    works: bool,
    seen: Arc<Mutex<Vec<u64>>>,
}

impl Decoder for FakeDecoder {
    fn codec(&self) -> Codec {
        self.codec
    }

    fn backend(&self) -> DecoderBackend {
        self.backend
    }

    fn decode(&mut self, slices: &[EncodedSlice]) -> Result<Option<RawFrame>, CodecError> {
        let id = slices.first().map_or(0, |slice| slice.frame_id);
        self.seen.lock().unwrap().push(id);
        if self.works {
            Ok(Some(RawFrame::cpu(
                id,
                (2, 2),
                PixelFormat::I420,
                2,
                vec![0; RawFrame::i420_len(2, 2)],
            )))
        } else {
            Err(CodecError::Backend("always fails".into()))
        }
    }

    fn reset(&mut self) {}
}

pub(super) fn run_decode(
    control: &DecodeControl,
    shared: &Shared,
    frames: &[(u64, bool)],
) -> Vec<u64> {
    let ledger = LatencyLedger::new();
    let (tx, rx) = bounded::<Compressed>(frames.len().max(1));
    let (out_tx, out_rx) = bounded::<RawFrame>(frames.len().max(1));
    for &(frame_id, keyframe) in frames {
        tx.send(Compressed {
            frame_id,
            keyframe,
            data: vec![1, 2, 3],
        })
        .unwrap();
    }
    drop(tx);
    decode_loop(
        None,
        rx,
        out_tx,
        out_rx.clone(),
        shared,
        &ledger,
        Some(control),
    )
    .unwrap();
    out_rx.try_iter().map(|frame| frame.frame_id).collect()
}

pub(super) fn fake_opener(
    broken: Vec<(Codec, DecoderBackend)>,
    seen: Arc<Mutex<Vec<u64>>>,
) -> DecoderOpener {
    Box::new(move |set, codec, _format| {
        let &(_, backend) = set
            .available()
            .iter()
            .find(|(c, _)| *c == codec)
            .ok_or_else(|| CodecError::Unsupported("none left".into()))?;
        Ok(Box::new(FakeDecoder {
            codec,
            backend,
            works: !broken.contains(&(codec, backend)),
            seen: Arc::clone(&seen),
        }))
    })
}

pub(super) fn av1_set() -> DecoderSet {
    DecoderSet::new([
        (Codec::Av1, DecoderBackend::Vaapi),
        (Codec::Av1, DecoderBackend::Software),
        (Codec::H264, DecoderBackend::Software),
    ])
}
