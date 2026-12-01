use bytes::Bytes;
use coroom_proto::media::{ObjectHeader, Track};

use super::state::SentGroup;
use super::{MediaSender, SendReport};
use crate::TransportError;
use crate::fec;
use crate::media::pacing::pacing_duration;
use crate::media::repair::floor_repairs;
use crate::media::timer::send_paced;
use crate::media::{HISTORY_GROUPS, LENGTH_PREFIX, datagram};

const CUMULATIVE_GROUPS: usize = 512;

struct Objects {
    sources: Vec<Bytes>,
    repairs: Vec<Bytes>,
}

impl MediaSender {
    pub(super) fn symbol_size(&self) -> Result<usize, TransportError> {
        let max_packet = self.conn.max_packet();
        if max_packet < ObjectHeader::LEN + 64 {
            return Err(TransportError::Protocol(format!(
                "the path only allows datagrams of {max_packet} bytes"
            )));
        }
        Ok(max_packet - ObjectHeader::LEN)
    }

    pub async fn send_frame(
        &self,
        track: Track,
        group: u32,
        keyframe: bool,
        payload: &[u8],
    ) -> Result<SendReport, TransportError> {
        let symbol_size = self.symbol_size()?;
        let too_large = |_| TransportError::FrameTooLarge(payload.len());
        let count = (LENGTH_PREFIX + payload.len()).div_ceil(symbol_size);
        let object_count = u16::try_from(count).map_err(too_large)?;
        let length = u32::try_from(payload.len()).map_err(too_large)?;
        let mut data = Vec::with_capacity(count * symbol_size);
        data.extend_from_slice(&length.to_be_bytes());
        data.extend_from_slice(payload);

        let (ratio, epoch_hint) = self
            .state
            .lock()
            .map(|state| (state.repair_ratio, state.epoch_hint))
            .unwrap_or((0.0, 0));
        let header = ObjectHeader {
            track,
            flags: if keyframe { ObjectHeader::KEYFRAME } else { 0 },
            group,
            object: 0,
            object_count,
            payload_len: 0,
            epoch_hint,
        };
        let mut repair_count = if ratio > 0.0 {
            ((count as f64 * ratio).ceil() as usize)
                .min(count)
                .min(usize::from(u16::MAX))
        } else {
            0
        };
        if track == Track::Video {
            repair_count = floor_repairs(count, repair_count, self.fec_floor());
        }
        let objects = packetize(header, data, symbol_size, repair_count);
        let bytes: usize = objects
            .sources
            .iter()
            .chain(&objects.repairs)
            .map(Bytes::len)
            .sum();
        self.record(track, group, &objects.sources, bytes);

        let report = SendReport {
            sources: objects.sources.len(),
            repairs: objects.repairs.len(),
            bytes,
        };
        let (pace_kbps, headroom, capped) = self.pacing_plan_capped();
        let pacing = pacing_duration(
            bytes,
            pace_kbps,
            self.frame_interval(),
            keyframe,
            headroom,
            capped,
            &self.config.pacing,
        );
        let all: Vec<Bytes> = objects.sources.into_iter().chain(objects.repairs).collect();
        send_paced(&self.conn, all, pacing, group, &self.timer_lag).await?;
        Ok(report)
    }

    fn record(&self, track: Track, group: u32, sources: &[Bytes], bytes: usize) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let count = sources.len();
        let sent_us = state.clock.now_us();
        state.sources_sent += count as u64;
        state.bytes_sent += bytes as u64;
        if track == Track::Video {
            state.video_objects = if state.video_objects < 1.0 {
                count as f64
            } else {
                state.video_objects * 0.9 + count as f64 * 0.1
            };
        }
        let entry = (group, state.sources_sent, state.bytes_sent);
        state.cumulative.push_back(entry);
        while state.cumulative.len() > CUMULATIVE_GROUPS {
            state.cumulative.pop_front();
        }
        state.history.push_back(SentGroup {
            track,
            group,
            sources: sources.to_vec(),
            sent_us,
            last_nack: None,
        });
        while state.history.len() > HISTORY_GROUPS {
            state.history.pop_front();
        }
    }
}

fn packetize(
    header: ObjectHeader,
    mut data: Vec<u8>,
    symbol_size: usize,
    repairs: usize,
) -> Objects {
    let count = usize::from(header.object_count);
    let sources = data
        .chunks(symbol_size)
        .enumerate()
        .map(|(index, chunk)| {
            let last = index + 1 == count;
            let header = ObjectHeader {
                flags: header.flags | if last { ObjectHeader::LAST_OBJECT } else { 0 },
                object: index as u16,
                payload_len: chunk.len() as u16,
                ..header
            };
            datagram(header, chunk)
        })
        .collect();
    let mut objects = Objects {
        sources,
        repairs: Vec::new(),
    };
    if repairs == 0 {
        return objects;
    }
    data.resize(count * symbol_size, 0);
    if let Some(symbols) = fec::encode_repairs(&data, symbol_size, repairs as u32) {
        objects.repairs = symbols
            .iter()
            .enumerate()
            .map(|(index, symbol)| {
                let header = ObjectHeader {
                    flags: header.flags | ObjectHeader::REPAIR,
                    object: index as u16,
                    payload_len: symbol.len() as u16,
                    ..header
                };
                datagram(header, symbol)
            })
            .collect();
    }
    objects
}
