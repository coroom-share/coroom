use coroom_codec::picture::{Format, Player, decode, prepare, prepare_rgba};

use crate::common::Seeds;
use crate::png::{gray_png, png};

const PALETTE: [u8; 12] = [200, 30, 30, 30, 200, 30, 30, 30, 200, 240, 240, 240];

const WEBP: [u8; 34] = [
    0x52, 0x49, 0x46, 0x46, 0x1a, 0, 0, 0, 0x57, 0x45, 0x42, 0x50, 0x56, 0x50, 0x38, 0x4c, 0x0d, 0,
    0, 0, 0x2f, 0, 0, 0, 0x10, 0x07, 0x10, 0x11, 0x11, 0x88, 0x88, 0xfe, 0x07, 0,
];

struct Shown {
    place: [u8; 4],
    dispose: u8,
    local: bool,
    interlaced: bool,
}

fn gif(size: [u8; 2], blocks: &[u8], frames: &[Shown]) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend([size[0], 0, size[1], 0, 0x81, 0, 0]);
    out.extend(PALETTE);
    out.extend(blocks);
    for (index, frame) in (0..).zip(frames) {
        let [left, top, width, height] = frame.place;
        out.extend([0x21, 0xf9, 4, (frame.dispose << 2) | 1, 5 * index, 0, 3, 0]);
        let flags = u8::from(frame.local) * 0x81 + u8::from(frame.interlaced) * 0x40;
        out.extend([0x2c, left, 0, top, 0, width, 0, height, 0, flags]);
        if frame.local {
            out.extend(PALETTE.iter().rev());
        }
        let pixels: Vec<u8> = (0..width * height).map(|at| (at / 3 + index) % 4).collect();
        let mut codes = Vec::new();
        for part in pixels.chunks(126) {
            codes.push(0x80);
            codes.extend(part);
        }
        codes.push(0x81);
        out.push(7);
        for part in codes.chunks(255) {
            out.push(part.len() as u8);
            out.extend(part);
        }
        out.push(0);
    }
    out.push(0x3b);
    out
}

fn animation() -> Vec<u8> {
    let shown = |place, dispose, local, interlaced| Shown {
        place,
        dispose,
        local,
        interlaced,
    };
    gif(
        [14, 9],
        b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x02\0\0",
        &[
            shown([0, 0, 14, 9], 1, false, false),
            shown([2, 1, 7, 6], 3, true, true),
            shown([4, 3, 10, 6], 2, false, false),
            shown([13, 8, 1, 1], 0, true, false),
        ],
    )
}

fn photo() -> Vec<u8> {
    let pixel = |at: u32| {
        let grain = at.wrapping_mul(0x9e37_79b1).rotate_left(11).to_le_bytes();
        [
            90 + grain[0] % 16,
            60 + grain[1] % 16,
            40 + grain[2] % 16,
            255,
        ]
    };
    let rgba: Vec<u8> = (0..48 * 40).flat_map(pixel).collect();
    let picture = prepare_rgba(48, 40, &rgba).expect("a photo");
    assert_eq!(picture.format, Format::Jpeg);
    picture.bytes
}

type Scan<'a> = (&'a [u8], [u8; 3]);

const FRAME: &[u8] = &[8, 0, 24, 0, 40, 3, 1, 0x22, 0, 2, 0x11, 0, 3, 0x12, 0];

fn segment(out: &mut Vec<u8>, marker: u8, body: &[u8]) {
    out.extend([0xff, marker, 0, body.len() as u8 + 2]);
    out.extend(body);
}

fn jpeg(marker: u8, frame: &[u8], scans: &[Scan<'_>]) -> Vec<u8> {
    let mut out = vec![0xff, 0xd8];
    segment(&mut out, 0xdb, &[&[0][..], &[1; 64]].concat());
    for table in [0x00, 0x10] {
        let counts = [0, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let codes = [&[table][..], &counts, &[0, 1, 2]].concat();
        segment(&mut out, 0xc4, &codes);
    }
    segment(&mut out, 0xdd, &[0, 2]);
    segment(&mut out, marker, frame);
    for (components, range) in scans {
        let mut scan = vec![components.len() as u8];
        scan.extend(components.iter().flat_map(|&component| [component, 0]));
        scan.extend(range);
        segment(&mut out, 0xda, &scan);
        out.extend([0x11, 0x24, 0x40, 0xff, 0xd0, 0x09, 0x12, 0x00]);
    }
    out.extend([0xff, 0xd9]);
    out
}

fn hidden_frame() -> Vec<u8> {
    let mut out = vec![0xff, 0xd8];
    segment(&mut out, 0xe0, b"JFIF");
    segment(&mut out, 0xc0, FRAME);
    segment(&mut out, 0xee, b"Adobe\0\x64\0\0\0\0\x02");
    let hidden = [8, 0, 24, 0, 40, 2, 1, 0x11, 0, 2, 0x11, 0];
    let rest = jpeg(0xc2, &hidden, &[(&[1, 2], [0, 0, 0])]);
    out.extend(&rest[2..]);
    out
}

pub fn picture(seeds: &mut Seeds) {
    let rows = |channels: u8| -> Vec<u8> {
        let row = move |y: u8| (0..12 * channels).map(move |x| x.wrapping_mul(y * 5 + 7));
        (0..8)
            .flat_map(|y| std::iter::once(0).chain(row(y)))
            .collect()
    };
    let photo = photo();
    let animation = animation();
    let single = &[Shown {
        place: [1, 1, 5, 4],
        dispose: 0,
        local: false,
        interlaced: false,
    }];
    let whole = [0, 63, 0];
    let scans: [Scan<'_>; 3] = [(&[1], whole), (&[2, 3], whole), (&[1, 2, 3], whole)];
    let refined: [Scan<'_>; 4] = [
        (&[1, 2, 3], [0, 0, 1]),
        (&[1], [1, 63, 2]),
        (&[1], [1, 63, 0x21]),
        (&[1, 2, 3], [0, 0, 0x10]),
    ];
    let good = [
        ("png-rgb", png((12, 8), 2, &rows(3))),
        ("png-rgba", png((12, 8), 6, &rows(4))),
        ("png-gray", gray_png((16, 16), (16, 16))),
        ("jpeg", photo.clone()),
        ("jpeg-scans", jpeg(0xc0, FRAME, &scans)),
        ("jpeg-progressive", jpeg(0xc2, FRAME, &refined)),
        ("webp", WEBP.to_vec()),
        ("gif", animation.clone()),
        ("gif-single", gif([8, 6], b"", single)),
    ];
    for (name, bytes) in &good {
        prepare(bytes).unwrap_or_else(|err| panic!("{name}: {err}"));
        seeds.write("codec_picture", name, bytes);
    }
    assert!(decode(&animation, None).is_ok() && decode(&photo, None).is_ok());
    assert!(Player::open(animation.clone().into(), None).is_ok());
    let huge = gray_png((60_000, 60_000), (16, 16));
    seeds.write("codec_picture", "png-huge-header", &huge);
    seeds.write("codec_picture", "jpeg-hidden-frame", &hidden_frame());
    let cut = &animation[..animation.len() - 40];
    seeds.write("codec_picture", "gif-truncated", cut);
}
