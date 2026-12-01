use std::sync::Arc;
use std::time::Instant;

use super::machine::{MediaCodecDecoder, Ready};
use super::{CLOSED, CodecOps, OutputFormat};
use crate::gpu::GpuImage;
use crate::mediacodec::info::{KEY_HEIGHT, KEY_WIDTH, format_params};
use crate::mediacodec::surface::{OutputOwner, Release, SurfaceFrame};
use crate::{Codec, CodecError, Decoder, DecoderBackend, EncodedSlice, RawFrame};

impl<C: CodecOps> Decoder for MediaCodecDecoder<C> {
    fn codec(&self) -> Codec {
        self.codec
    }

    fn backend(&self) -> DecoderBackend {
        DecoderBackend::MediaCodec
    }

    fn decode(&mut self, slices: &[EncodedSlice]) -> Result<Option<RawFrame>, CodecError> {
        let Some(first) = slices.first() else {
            return Ok(None);
        };
        let arrival = Instant::now();
        self.wait.note_arrival(arrival);
        if let Some(err) = self.cell.take_surface_error() {
            self.reconfigure = true;
            return Err(CodecError::Backend(format!(
                "could not change the surface: {err}"
            )));
        }
        let frame_id = first.frame_id;
        let keyframe = slices.iter().any(|slice| slice.keyframe);
        let data: Vec<&[u8]> = slices.iter().map(|slice| slice.data.as_slice()).collect();
        if data.iter().all(|part| part.is_empty()) {
            return Ok(None);
        }
        let cell = Arc::clone(&self.cell);
        let state = cell.read();
        let Some(codec) = state.codec.as_ref() else {
            return Err(CodecError::Backend(CLOSED.to_owned()));
        };
        let generation = state.generation;
        let mut latest: Option<Ready> = None;
        let result = self.decode_locked(codec, &data, (frame_id, keyframe), arrival, &mut latest);
        if result.is_err()
            && let Some(ready) = latest.take()
        {
            let _ = codec.release_output(ready.index, Release::Discard);
        }
        drop(state);
        result?;
        let size = self.frame_size();
        Ok(latest.map(|ready| {
            let owner: Arc<dyn OutputOwner> = cell;
            let frame = SurfaceFrame::new(
                owner,
                ready.index,
                generation,
                size,
                ready.pts_us,
                ready.decoded_at,
            );
            RawFrame::gpu(ready.frame_id, size, GpuImage::MediaCodec(Arc::new(frame)))
        }))
    }

    fn reset(&mut self) {
        self.book.clear();
        self.last_pts = None;
        self.origin = Instant::now();
        let reconfigure = std::mem::take(&mut self.reconfigure);
        if reconfigure {
            self.params = format_params(&self.info, self.codec, self.hint, self.max_input);
        }
        let flushed = !reconfigure && self.cell.flush().is_ok();
        if flushed {
            return;
        }
        self.format = OutputFormat::default();
        if self.cell.reconfigure(&self.params).is_ok() {
            return;
        }
        if self.cell.recreate(&self.factory, &self.params).is_err() {
            self.cell.close();
        }
    }

    fn cpu_copies(&self) -> u32 {
        0
    }
}

impl<C: CodecOps> MediaCodecDecoder<C> {
    fn frame_size(&self) -> (u32, u32) {
        self.format
            .visible_size()
            .or_else(|| self.params.size())
            .unwrap_or((0, 0))
    }
}

impl<C: CodecOps> Drop for MediaCodecDecoder<C> {
    fn drop(&mut self) {
        self.cell.close();
    }
}

impl<C: CodecOps> std::fmt::Debug for MediaCodecDecoder<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaCodecDecoder")
            .field("codec", &self.codec)
            .field("component", &self.info.name)
            .field(
                "size",
                &(self.params.i32(KEY_WIDTH), self.params.i32(KEY_HEIGHT)),
            )
            .field("pipelined", &self.wait.pipelined())
            .finish_non_exhaustive()
    }
}
