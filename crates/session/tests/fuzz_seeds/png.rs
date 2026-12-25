use crate::common::{Seeds, prefixed};

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xedb8_8320
            };
        }
    }
    !crc
}

pub fn gray_png(header: (u32, u32), data: (u32, u32)) -> Vec<u8> {
    let mut raw = Vec::new();
    for y in 0..data.1 {
        raw.push(0);
        raw.extend((0..data.0).map(|x| (x * 16 + y * 4) as u8));
    }
    png(header, 0, &raw)
}

pub fn png(header: (u32, u32), colour: u8, raw: &[u8]) -> Vec<u8> {
    let length = u16::try_from(raw.len()).expect("fits in one block");
    let mut zlib = vec![0x78, 0x01, 0x01];
    zlib.extend_from_slice(&length.to_le_bytes());
    zlib.extend_from_slice(&(!length).to_le_bytes());
    zlib.extend_from_slice(raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&header.0.to_be_bytes());
    ihdr.extend_from_slice(&header.1.to_be_bytes());
    ihdr.extend_from_slice(&[8, colour, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, body) in [
        (b"IHDR", ihdr.as_slice()),
        (b"IDAT", zlib.as_slice()),
        (b"IEND", &[][..]),
    ] {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        let crc = crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }
    out
}

pub fn avatar(seeds: &mut Seeds) {
    seeds.write("server_avatar", "gray-16", &gray_png((16, 16), (16, 16)));
    seeds.write("server_avatar", "gray-64", &gray_png((64, 64), (64, 64)));
    seeds.write(
        "server_avatar",
        "rectangular",
        &gray_png((64, 32), (64, 32)),
    );
    seeds.write(
        "server_avatar",
        "huge-header",
        &gray_png((60_000, 60_000), (16, 16)),
    );
    let mut truncated = gray_png((64, 64), (64, 64));
    truncated.truncate(truncated.len() / 2);
    seeds.write("server_avatar", "truncated", &truncated);
}

pub fn codec(seeds: &mut Seeds) {
    let h264 = [
        &[0, 0, 0, 1, 0x09, 0xf0][..],
        &[0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1f],
        &[0, 0, 0, 1, 0x68, 0xce, 0x3c, 0x80],
        &[0, 0, 1, 0x65, 0x88, 0x84, 0x00],
        &[0, 0, 1, 0x65, 0x00, 0x11, 0x22],
    ]
    .concat();
    seeds.write("codec_slices", "h264", &prefixed(&[0], &h264));
    let hevc = [
        &[0, 0, 0, 1, 0x40, 0x01, 0x0c][..],
        &[0, 0, 0, 1, 0x42, 0x01, 0x01],
        &[0, 0, 1, 0x26, 0x01, 0xaf],
        &[0, 0, 1, 0x02, 0x01, 0xd0],
    ]
    .concat();
    seeds.write("codec_slices", "hevc", &prefixed(&[1], &hevc));
    let av1 = [
        &[0x12, 0x00][..],
        &[0x0a, 0x03, 0x00, 0x00, 0x00],
        &[0x32, 0x04, 0x10, 0x00, 0x00, 0x00],
        &[0x22, 0x02, 0x00, 0x00],
    ]
    .concat();
    seeds.write("codec_slices", "av1", &prefixed(&[2], &av1));
}
