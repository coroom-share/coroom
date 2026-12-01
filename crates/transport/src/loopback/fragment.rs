use coroom_proto::media::{ObjectHeader, Track};

use super::{LoopbackError, MAX_FRAME_LEN};

#[derive(Debug, Clone, Copy, Default)]
pub struct Fragmenter;

impl Fragmenter {
    pub const TRACK: Track = Track::Video;

    pub fn fragment(
        frame_id: u32,
        keyframe: bool,
        data: &[u8],
    ) -> Result<Vec<Vec<u8>>, LoopbackError> {
        if data.len() > MAX_FRAME_LEN {
            return Err(LoopbackError::FrameTooLarge(data.len()));
        }
        let count = data.len().div_ceil(ObjectHeader::MAX_PAYLOAD).max(1);
        let object_count =
            u16::try_from(count).map_err(|_| LoopbackError::FrameTooLarge(data.len()))?;
        let mut packets = Vec::with_capacity(count);
        for index in 0..object_count {
            let start = usize::from(index) * ObjectHeader::MAX_PAYLOAD;
            let end = (start + ObjectHeader::MAX_PAYLOAD).min(data.len());
            let payload = data.get(start..end).unwrap_or_default();
            let mut flags = 0;
            if keyframe {
                flags |= ObjectHeader::KEYFRAME;
            }
            if index + 1 == object_count {
                flags |= ObjectHeader::LAST_OBJECT;
            }
            let header = ObjectHeader {
                track: Self::TRACK,
                flags,
                group: frame_id,
                object: index,
                object_count,
                payload_len: payload.len() as u16,
                epoch_hint: 0,
            };
            let mut packet = Vec::with_capacity(ObjectHeader::LEN + payload.len());
            packet.extend_from_slice(&header.to_bytes());
            packet.extend_from_slice(payload);
            packets.push(packet);
        }
        Ok(packets)
    }
}
