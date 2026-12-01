use std::sync::Arc;
use std::time::{Duration, Instant};

use super::cell::CodecCell;
use super::pts::{Pending, PtsBook, next_pts};
use super::wait::{Phase, WaitPolicy};
use super::{
    BUFFER_FLAG_DECODE_ONLY, BUFFER_FLAG_END_OF_STREAM, CodecOps, Factory, OUTPUT_WAIT_LIMIT,
    OutputEvent, OutputFormat, QueueError,
};
use crate::mediacodec::info::{AndroidDecoderInfo, FormatParams, format_params, grown_input_size};
use crate::mediacodec::surface::{Release, SurfaceSlot, SurfaceUser};
use crate::{Codec, CodecError, StreamHint};

pub(crate) struct MediaCodecDecoder<C: CodecOps> {
    pub(super) codec: Codec,
    pub(super) info: AndroidDecoderInfo,
    pub(super) hint: Option<StreamHint>,
    pub(super) cell: Arc<CodecCell<C>>,
    pub(super) factory: Factory<C>,
    pub(super) params: FormatParams,
    pub(super) max_input: Option<usize>,
    pub(super) reconfigure: bool,
    pub(super) book: PtsBook,
    pub(super) wait: WaitPolicy,
    pub(super) format: OutputFormat,
    pub(super) origin: Instant,
    pub(super) last_pts: Option<u64>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Ready {
    pub(super) index: usize,
    pub(super) pts_us: u64,
    pub(super) frame_id: u64,
    pub(super) decoded_at: Instant,
}

impl<C: CodecOps> MediaCodecDecoder<C> {
    pub(crate) fn open(
        codec: Codec,
        info: AndroidDecoderInfo,
        hint: Option<StreamHint>,
        slot: &SurfaceSlot,
        factory: Factory<C>,
    ) -> Result<Self, CodecError> {
        let params = format_params(&info, codec, hint, None);
        let cell = Arc::new(CodecCell::new(slot.clone()));
        slot.attach_with(|surface| {
            let created = factory(&params, surface).map_err(|err| {
                CodecError::Backend(format!("could not open {}: {err}", info.name))
            })?;
            cell.write().codec = Some(created);
            let user: Arc<dyn SurfaceUser> = cell.clone();
            Ok(((), user))
        })?;
        Ok(Self {
            codec,
            info,
            hint,
            cell,
            factory,
            params,
            max_input: None,
            reconfigure: false,
            book: PtsBook::default(),
            wait: WaitPolicy::new(hint),
            format: OutputFormat::default(),
            origin: Instant::now(),
            last_pts: None,
        })
    }

    #[cfg(test)]
    pub(crate) fn component(&self) -> &str {
        &self.info.name
    }

    fn drain(
        &mut self,
        codec: &C,
        wait: Duration,
        phase: Phase,
        own: Option<u64>,
        latest: &mut Option<Ready>,
    ) -> Result<(), CodecError> {
        let deadline = Instant::now() + wait;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let event = codec
                .dequeue_output(remaining)
                .map_err(CodecError::Backend)?;
            let (index, pts_us, flags) = match event {
                OutputEvent::Frame {
                    index,
                    pts_us,
                    flags,
                } => (index, pts_us, flags),
                OutputEvent::FormatChanged => {
                    self.format = codec.output_format();
                    continue;
                }
                OutputEvent::TryAgain => return Ok(()),
            };
            let now = Instant::now();
            let shown = flags & (BUFFER_FLAG_DECODE_ONLY | BUFFER_FLAG_END_OF_STREAM) == 0;
            let pending = if shown { self.book.take(pts_us) } else { None };
            let Some(pending) = pending else {
                let _ = codec.release_output(index, Release::Discard);
                continue;
            };
            let is_own = own == Some(pts_us);
            self.wait.note_output(&pending, phase, is_own, now);
            let ready = Ready {
                index,
                pts_us,
                frame_id: pending.frame_id,
                decoded_at: now,
            };
            if let Some(older) = latest.replace(ready) {
                let _ = codec.release_output(older.index, Release::Discard);
            }
            if is_own {
                return Ok(());
            }
        }
    }

    fn queue(
        &mut self,
        codec: &C,
        data: &[&[u8]],
        arrival: Instant,
        latest: &mut Option<Ready>,
    ) -> Result<u64, CodecError> {
        let free = codec
            .dequeue_input(Duration::ZERO)
            .map_err(CodecError::Backend)?;
        let index = match free {
            Some(index) => index,
            None => {
                self.drain(codec, Duration::ZERO, Phase::BeforeQueue, None, latest)?;
                let remaining =
                    (arrival + OUTPUT_WAIT_LIMIT).saturating_duration_since(Instant::now());
                codec
                    .dequeue_input(remaining)
                    .map_err(CodecError::Backend)?
                    .ok_or_else(|| {
                        CodecError::Backend(format!(
                            "{} accepts no more data (no free input buffer)",
                            self.info.name
                        ))
                    })?
            }
        };
        let pts_us = next_pts(self.origin, arrival, self.last_pts);
        match codec.queue_input(index, data, pts_us) {
            Ok(()) => {
                self.last_pts = Some(pts_us);
                Ok(pts_us)
            }
            Err(QueueError::TooLarge { capacity }) => {
                let total: usize = data.iter().map(|part| part.len()).sum();
                self.max_input = Some(grown_input_size(total).max(self.max_input.unwrap_or(0)));
                self.reconfigure = true;
                Err(CodecError::Backend(format!(
                    "the access unit ({total} bytes) does not fit in the input buffer \
                     ({capacity} bytes)"
                )))
            }
            Err(QueueError::Failed(err)) => Err(CodecError::Backend(err)),
        }
    }

    pub(super) fn decode_locked(
        &mut self,
        codec: &C,
        data: &[&[u8]],
        (frame_id, keyframe): (u64, bool),
        arrival: Instant,
        latest: &mut Option<Ready>,
    ) -> Result<(), CodecError> {
        self.drain(codec, Duration::ZERO, Phase::BeforeQueue, None, latest)?;
        let pts_us = self.queue(codec, data, arrival, latest)?;
        let queued_at = Instant::now();
        self.book.push(Pending {
            pts_us,
            frame_id,
            queued_at,
            keyframe,
        });
        let wait = self.wait.output_wait(keyframe, arrival, queued_at);
        self.drain(codec, wait, Phase::AfterQueue, Some(pts_us), latest)
    }
}
