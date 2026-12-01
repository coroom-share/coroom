use crate::TransportError;

pub(super) const STREAM_TYPE_CONTROL: u64 = 0x00;
pub(super) const FRAME_HEADERS: u64 = 0x01;
pub(super) const FRAME_SETTINGS: u64 = 0x04;
pub(super) const FRAME_WEBTRANSPORT_STREAM: u64 = 0x41;

const SETTING_QPACK_MAX_TABLE_CAPACITY: u64 = 0x01;
const SETTING_QPACK_BLOCKED_STREAMS: u64 = 0x07;
const SETTING_H3_DATAGRAM: u64 = 0x33;
const SETTING_ENABLE_WEBTRANSPORT: u64 = 0x2b60_3742;
const SETTING_WT_MAX_SESSIONS_OLD: u64 = 0x2b60_3743;
const SETTING_WT_MAX_SESSIONS: u64 = 0xc671_706a;

const MAX_FRAME: u64 = 64 * 1024;

pub(super) fn put_varint(out: &mut Vec<u8>, value: u64) {
    if value < 1 << 6 {
        out.push(value as u8);
    } else if value < 1 << 14 {
        out.extend_from_slice(&((value as u16) | 0x4000).to_be_bytes());
    } else if value < 1 << 30 {
        out.extend_from_slice(&((value as u32) | 0x8000_0000).to_be_bytes());
    } else {
        out.extend_from_slice(&(value | 0xc000_0000_0000_0000).to_be_bytes());
    }
}

pub(super) fn get_varint(bytes: &[u8]) -> Option<(u64, usize)> {
    let first = *bytes.first()?;
    let len = 1usize << (first >> 6);
    let raw = bytes.get(..len)?;
    let value = raw[1..]
        .iter()
        .fold(u64::from(first & 0x3f), |value, byte| {
            (value << 8) | u64::from(*byte)
        });
    Some((value, len))
}

pub(super) async fn read_varint(recv: &mut quinn::RecvStream) -> Result<u64, TransportError> {
    let mut raw = [0u8; 8];
    recv.read_exact(&mut raw[..1]).await?;
    let len = 1usize << (raw[0] >> 6);
    recv.read_exact(&mut raw[1..len]).await?;
    get_varint(&raw[..len])
        .map(|(value, _)| value)
        .ok_or_else(|| TransportError::Protocol("invalid QUIC varint".to_owned()))
}

pub(super) async fn read_frame(
    recv: &mut quinn::RecvStream,
) -> Result<(u64, Vec<u8>), TransportError> {
    let kind = read_varint(recv).await?;
    let len = read_varint(recv).await?;
    if len > MAX_FRAME {
        return Err(TransportError::Protocol(format!(
            "HTTP/3 frame of {len} bytes"
        )));
    }
    let mut payload = vec![0u8; len as usize];
    recv.read_exact(&mut payload).await?;
    Ok((kind, payload))
}

pub(super) fn frame(kind: u64, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 16);
    put_varint(&mut out, kind);
    put_varint(&mut out, payload.len() as u64);
    out.extend_from_slice(payload);
    out
}

pub(super) fn client_settings() -> Vec<u8> {
    let mut payload = Vec::new();
    for (id, value) in [
        (SETTING_QPACK_MAX_TABLE_CAPACITY, 0),
        (SETTING_QPACK_BLOCKED_STREAMS, 0),
        (SETTING_H3_DATAGRAM, 1),
        (SETTING_ENABLE_WEBTRANSPORT, 1),
        (SETTING_WT_MAX_SESSIONS_OLD, 1),
        (SETTING_WT_MAX_SESSIONS, 1),
    ] {
        put_varint(&mut payload, id);
        put_varint(&mut payload, value);
    }
    let mut out = Vec::new();
    put_varint(&mut out, STREAM_TYPE_CONTROL);
    out.extend(frame(FRAME_SETTINGS, &payload));
    out
}

pub(super) fn server_supports_webtransport(payload: &[u8]) -> bool {
    let mut rest = payload;
    let mut enabled = false;
    while let Some((id, used)) = get_varint(rest) {
        rest = &rest[used..];
        let Some((value, used)) = get_varint(rest) else {
            return false;
        };
        rest = &rest[used..];
        enabled |= matches!(
            id,
            SETTING_ENABLE_WEBTRANSPORT | SETTING_WT_MAX_SESSIONS_OLD | SETTING_WT_MAX_SESSIONS
        ) && value > 0;
    }
    enabled
}
