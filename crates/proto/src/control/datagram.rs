use super::{ControlMessage, MEMBER_NAME_MAX, MEMBERS_MAX, Member};
use crate::media::{ObjectHeader, ProtoError, Track};

impl ControlMessage {
    pub fn members_within_limits(members: &[Member]) -> bool {
        members.len() <= MEMBERS_MAX && members.iter().all(|m| m.name.len() <= MEMBER_NAME_MAX)
    }

    pub fn is_urgent(&self) -> bool {
        matches!(
            self,
            ControlMessage::Nack { .. }
                | ControlMessage::KeyframeRequest { .. }
                | ControlMessage::Feedback(_)
        )
    }

    pub fn fits_datagram(&self) -> bool {
        self.is_urgent() || matches!(self, ControlMessage::Cursor { .. })
    }
}

pub fn control_datagram(message: &ControlMessage) -> Option<Vec<u8>> {
    if !message.is_urgent() {
        return None;
    }
    control_datagram_tagged(message, 0)
}

pub fn control_datagram_tagged(message: &ControlMessage, tag: u32) -> Option<Vec<u8>> {
    if !message.fits_datagram() {
        return None;
    }
    let mut out = postcard::to_extend(message, vec![0; ObjectHeader::LEN]).ok()?;
    let len = u16::try_from(out.len() - ObjectHeader::LEN).ok()?;
    if usize::from(len) > ObjectHeader::MAX_PAYLOAD {
        return None;
    }
    let header = ObjectHeader {
        track: Track::Control,
        flags: ObjectHeader::LAST_OBJECT,
        group: tag,
        object: 0,
        object_count: 1,
        payload_len: len,
        epoch_hint: 0,
    };
    header.write_to(out.first_chunk_mut::<{ ObjectHeader::LEN }>()?);
    Some(out)
}

pub fn is_control_datagram(bytes: &[u8]) -> bool {
    matches!(bytes, [version, track, ..] if *version == ObjectHeader::VERSION && *track == Track::Control.id())
}

pub fn parse_control_datagram(bytes: &[u8]) -> Result<ControlMessage, ProtoError> {
    parse_control_datagram_tagged(bytes).map(|(_, message)| message)
}

pub fn parse_control_datagram_tagged(bytes: &[u8]) -> Result<(u32, ControlMessage), ProtoError> {
    let (header, payload) = ObjectHeader::parse_datagram(bytes)?;
    if header.track != Track::Control || header.object_count != 1 {
        return Err(ProtoError::Inconsistent("not a control datagram"));
    }
    match crate::codec::decode::<ControlMessage>(payload) {
        Ok(message) if message.fits_datagram() => Ok((header.group, message)),
        Ok(_) => Err(ProtoError::Inconsistent(
            "control message that does not travel in datagrams",
        )),
        Err(_) => Err(ProtoError::Inconsistent("invalid control message")),
    }
}
