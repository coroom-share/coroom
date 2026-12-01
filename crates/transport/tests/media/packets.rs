use std::time::Duration;

use coroom_transport::proto::media::{ObjectHeader, Track};

pub const INTERVAL: Duration = Duration::from_micros(16_667);

pub const SYMBOL: usize = 1184;

pub fn datagram(header: ObjectHeader, payload: &[u8]) -> Vec<u8> {
    let mut out = header.to_bytes().to_vec();
    out.extend_from_slice(payload);
    out
}

pub fn last_flag(index: usize, count: usize) -> u8 {
    if index + 1 == count {
        ObjectHeader::LAST_OBJECT
    } else {
        0
    }
}

pub fn probe_datagram(train: u32, index: u16, count: u16) -> Vec<u8> {
    let header = ObjectHeader {
        track: Track::Probe,
        flags: last_flag(usize::from(index), usize::from(count)),
        group: train,
        object: index,
        object_count: count,
        payload_len: 1000,
        epoch_hint: 0,
    };
    datagram(header, &[0u8; 1000])
}

pub fn packetize(group: u32, payload: &[u8]) -> Vec<Vec<u8>> {
    let mut data = (payload.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(payload);
    let count = data.len().div_ceil(SYMBOL);
    data.chunks(SYMBOL)
        .enumerate()
        .map(|(i, chunk)| {
            let header = ObjectHeader {
                track: Track::Video,
                flags: last_flag(i, count),
                group,
                object: i as u16,
                object_count: count as u16,
                payload_len: chunk.len() as u16,
                epoch_hint: 0,
            };
            datagram(header, chunk)
        })
        .collect()
}

pub fn payload(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u8).wrapping_mul(29) ^ seed)
        .collect()
}
