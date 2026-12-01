use std::collections::BTreeMap;

use coroom_proto::media::{ObjectHeader, ProtoError};

use super::{CompleteFrame, Fragmenter, MAX_FRAMES_IN_FLIGHT};

#[derive(Debug)]
struct PartialFrame {
    keyframe: bool,
    fragments: Vec<Option<Vec<u8>>>,
    missing: usize,
}

#[derive(Debug, Default)]
pub struct Reassembler {
    partial: BTreeMap<u32, PartialFrame>,
    floor: u32,
    dropped: u64,
}

impl Reassembler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    pub fn in_flight(&self) -> usize {
        self.partial.len()
    }

    pub fn push(&mut self, packet: &[u8]) -> Result<Option<CompleteFrame>, ProtoError> {
        let (header, payload) = ObjectHeader::parse_datagram(packet)?;
        if header.is_repair() || header.track != Fragmenter::TRACK {
            return Err(ProtoError::Inconsistent(
                "the local loop carries only video source objects",
            ));
        }
        let frame_id = header.group;
        if frame_id < self.floor {
            return Ok(None);
        }

        let count = usize::from(header.object_count);
        let partial = self
            .partial
            .entry(frame_id)
            .or_insert_with(|| PartialFrame {
                keyframe: header.is_keyframe(),
                fragments: vec![None; count],
                missing: count,
            });
        if partial.fragments.len() != count || partial.keyframe != header.is_keyframe() {
            return Err(ProtoError::Inconsistent(
                "the fragments of a frame do not match",
            ));
        }
        let slot = &mut partial.fragments[usize::from(header.object)];
        if slot.is_none() {
            *slot = Some(payload.to_vec());
            partial.missing -= 1;
        }

        if partial.missing == 0 {
            let Some(done) = self.partial.remove(&frame_id) else {
                return Ok(None);
            };
            let older = self.partial.range(..frame_id).count();
            self.dropped += older as u64;
            self.partial = self.partial.split_off(&frame_id);
            self.floor = frame_id.saturating_add(1);
            let len = done.fragments.iter().flatten().map(Vec::len).sum();
            let mut data = Vec::with_capacity(len);
            for fragment in done.fragments.iter().flatten() {
                data.extend_from_slice(fragment);
            }
            return Ok(Some(CompleteFrame {
                frame_id,
                keyframe: done.keyframe,
                data,
            }));
        }

        while self.partial.len() > MAX_FRAMES_IN_FLIGHT {
            if let Some((oldest, _)) = self.partial.pop_first() {
                self.dropped += 1;
                self.floor = self.floor.max(oldest.saturating_add(1));
            }
        }
        Ok(None)
    }
}
