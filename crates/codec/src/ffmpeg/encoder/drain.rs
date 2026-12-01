use std::time::{Duration, Instant};

use rsmpeg::avcodec::AVPacket;
use rsmpeg::error::RsmpegError;
use rsmpeg::ffi;

use super::super::{backend_error, log_warning};
use super::{FfmpegEncoder, Submitted};
use crate::{CodecError, EncodedFrame, EncodedSlice};

const OUTPUT_WAIT_FRAMES: u32 = 3;

const OUTPUT_WAIT_MIN: Duration = Duration::from_millis(50);

const OUTPUT_POLL: Duration = Duration::from_micros(200);

const OUTPUT_SPIN: Duration = if cfg!(windows) {
    Duration::from_millis(4)
} else {
    Duration::ZERO
};

impl FfmpegEncoder {
    fn track(&mut self, submitted: Submitted) -> (i64, Duration) {
        let Submitted {
            pts,
            frame_id,
            image,
            fps,
        } = submitted;
        self.in_flight.push_back((pts, frame_id, image));
        let period = Duration::from_secs(1) / fps.max(1);
        (pts, (period * OUTPUT_WAIT_FRAMES).max(OUTPUT_WAIT_MIN))
    }

    pub(super) fn finish_frame(
        &mut self,
        submitted: Submitted,
    ) -> Result<Vec<EncodedSlice>, CodecError> {
        let (pts, wait) = self.track(submitted);
        self.drain(pts, wait)
    }

    pub(super) fn finish_frame_into(
        &mut self,
        submitted: Submitted,
        out: &mut Vec<u8>,
    ) -> Result<Option<EncodedFrame>, CodecError> {
        let (pts, wait) = self.track(submitted);
        self.drain_into(pts, wait, out)
    }

    fn drain_into(
        &mut self,
        pts: i64,
        wait: Duration,
        out: &mut Vec<u8>,
    ) -> Result<Option<EncodedFrame>, CodecError> {
        out.clear();
        let started = Instant::now();
        let deadline = started + wait;
        let mut encoded: Option<EncodedFrame> = None;
        let mut orphans = 0u32;
        let Some(session) = self.session.as_mut() else {
            return Ok(None);
        };
        loop {
            match session.ctx.receive_packet() {
                Ok(packet) => {
                    let (packet_pts, keyframe, data) = packet_bytes(&packet);
                    let mut frame_id = None;
                    while let Some(&(front_pts, id, _)) = self.in_flight.front() {
                        if front_pts > packet_pts {
                            break;
                        }
                        self.in_flight.pop_front();
                        frame_id = Some(id);
                    }
                    match frame_id.or(encoded.map(|e| e.frame_id)) {
                        Some(id) => {
                            out.extend_from_slice(data);
                            encoded = Some(EncodedFrame {
                                frame_id: encoded.map_or(id, |e| e.frame_id),
                                keyframe: keyframe || encoded.is_some_and(|e| e.keyframe),
                            });
                        }
                        None => orphans += 1,
                    }
                }
                Err(RsmpegError::EncoderDrainError) => {
                    let done = self
                        .in_flight
                        .front()
                        .is_none_or(|(front, _, _)| *front > pts);
                    let now = Instant::now();
                    if done || now >= deadline {
                        break;
                    }
                    if now.duration_since(started) < OUTPUT_SPIN {
                        std::thread::yield_now();
                    } else {
                        std::thread::sleep(OUTPUT_POLL);
                    }
                }
                Err(RsmpegError::EncoderFlushedError) => break,
                Err(err) => return Err(backend_error("receive the packet", &err)),
            }
        }
        if orphans > 0 {
            self.keyframe_requested = true;
            self.orphan_packets += u64::from(orphans);
            log_warning(&format!(
                "{} delivered {orphans} packet(s) with no pending frame; dropping them and \
                 requesting an intra frame",
                self.backend
            ));
        }
        Ok(encoded)
    }

    fn drain(&mut self, pts: i64, wait: Duration) -> Result<Vec<EncodedSlice>, CodecError> {
        let mut data = Vec::new();
        let Some(encoded) = self.drain_into(pts, wait, &mut data)? else {
            return Ok(Vec::new());
        };
        let ranges = crate::slices::split_slices(self.codec, &data);
        let count = u8::try_from(ranges.len()).unwrap_or(u8::MAX);
        Ok(ranges
            .into_iter()
            .enumerate()
            .map(|(index, range)| EncodedSlice {
                frame_id: encoded.frame_id,
                index: u8::try_from(index).unwrap_or(u8::MAX),
                count,
                keyframe: encoded.keyframe,
                data: data[range].to_vec(),
            })
            .collect())
    }
}

fn packet_bytes(packet: &AVPacket) -> (i64, bool, &[u8]) {
    let len = usize::try_from(packet.size).unwrap_or(0);
    let data: &[u8] = if packet.data.is_null() || len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(packet.data, len) }
    };
    let keyframe = packet.flags & ffi::AV_PKT_FLAG_KEY as i32 != 0;
    (packet.pts, keyframe, data)
}

#[cfg(test)]
pub(super) fn read_packet(packet: &AVPacket) -> (i64, bool, Vec<u8>) {
    let (pts, keyframe, data) = packet_bytes(packet);
    (pts, keyframe, data.to_vec())
}
