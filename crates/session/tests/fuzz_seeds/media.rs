use coroom_session::transport::fec;
use coroom_session::transport::proto::audio::AudioHeader;
use coroom_session::transport::proto::media::{ObjectHeader, Track};

use crate::common::{Seeds, chunks, prefixed};

fn frame_datagrams(track: Track, group: u32, payload: &[u8], repairs: u32) -> Vec<Vec<u8>> {
    let symbol = 64;
    let mut data = (payload.len() as u32).to_be_bytes().to_vec();
    data.extend_from_slice(payload);
    let total = data.len();
    let count = total.div_ceil(symbol);
    let mut out = Vec::new();
    for i in 0..count {
        let chunk = &data[i * symbol..((i + 1) * symbol).min(total)];
        let header = ObjectHeader {
            track,
            flags: if i + 1 == count {
                ObjectHeader::LAST_OBJECT | ObjectHeader::KEYFRAME
            } else {
                ObjectHeader::KEYFRAME
            },
            group,
            object: i as u16,
            object_count: count as u16,
            payload_len: chunk.len() as u16,
            epoch_hint: 1,
        };
        out.push(prefixed(&header.to_bytes(), chunk));
    }
    data.resize(count * symbol, 0);
    for (index, repair) in fec::encode_repairs(&data, symbol, repairs)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let header = ObjectHeader {
            track,
            flags: ObjectHeader::REPAIR | ObjectHeader::KEYFRAME,
            group,
            object: index as u16,
            object_count: count as u16,
            payload_len: repair.len() as u16,
            epoch_hint: 1,
        };
        out.push(prefixed(&header.to_bytes(), repair));
    }
    out
}

pub fn media(seeds: &mut Seeds, payload: &[u8]) {
    let video = frame_datagrams(Track::Video, 5, payload, 2);
    for (i, datagram) in video.iter().enumerate() {
        seeds.write("proto_media", &format!("object-{i}"), datagram);
    }
    let mut media_ops = Vec::new();
    for datagram in &video {
        media_ops.push(1);
        media_ops.extend_from_slice(&chunks([datagram.as_slice()]));
    }
    media_ops.extend_from_slice(&[0, 30]);
    seeds.write("transport_media", "frame-with-fec", &media_ops);
    let mut lossy_ops = Vec::new();
    for (i, datagram) in frame_datagrams(Track::Video, 0, payload, 3)
        .iter()
        .chain(&frame_datagrams(Track::Video, 2, payload, 0))
        .enumerate()
    {
        if i % 3 == 1 {
            continue;
        }
        lossy_ops.push(3);
        lossy_ops.extend_from_slice(&chunks([datagram.as_slice()]));
        lossy_ops.extend_from_slice(&[0, 9]);
    }
    seeds.write("transport_media", "losses-and-deadlines", &lossy_ops);
    let sources: Vec<&[u8]> = video
        .iter()
        .filter(|d| d[2] & ObjectHeader::REPAIR == 0)
        .map(Vec::as_slice)
        .collect();
    seeds.write("transport_loopback", "frame", &chunks(sources));
}

pub fn audio(seeds: &mut Seeds) {
    let audio = AudioHeader {
        seq: 9,
        capture_us: 123_456,
        frames: 1,
        flags: AudioHeader::FEC,
    };
    seeds.write(
        "proto_audio",
        "packet",
        &prefixed(&audio.to_bytes(), &[0xfc; 40]),
    );
    let redundant = AudioHeader {
        flags: AudioHeader::REDUNDANT,
        ..audio
    };
    let mut copies = Vec::new();
    coroom_transport::proto::audio::write_redundant(&[&[0xfa; 30], &[0xfb; 20]], &mut copies);
    copies.extend_from_slice(&[0xfc; 40]);
    seeds.write(
        "proto_audio",
        "packet-with-copies",
        &prefixed(&redundant.to_bytes(), &copies),
    );
    let mut jitter = Vec::new();
    for seq in 0..30u32 {
        if seq == 7 {
            continue;
        }
        jitter.push(1);
        jitter.extend_from_slice(&(1000 + seq).to_be_bytes());
        jitter.extend_from_slice(&(seq * 10_000).to_be_bytes());
        jitter.push(if seq % 5 == 0 { 2 } else { 0 });
        jitter.push(10);
        jitter.extend_from_slice(&chunks([&[0xfc; 60][..]]));
        jitter.extend_from_slice(&[0, 10]);
    }
    seeds.write("audio_jitter", "sequence-with-gap", &jitter);
    let mut wrap = Vec::new();
    for seq in [u32::MAX - 1, u32::MAX, 0, 1, 1, 0] {
        wrap.push(2);
        wrap.extend_from_slice(&seq.to_be_bytes());
        wrap.extend_from_slice(&[0, 0, 0, 0, 1, 10]);
        wrap.extend_from_slice(&chunks([&[1, 2, 3][..]]));
        wrap.extend_from_slice(&[3, 10]);
    }
    seeds.write("audio_jitter", "sequence-wrap", &wrap);
}
