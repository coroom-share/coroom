#[derive(Clone)]
pub struct Sample {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

fn sample(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Sample {
    let rgba = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| pixel(x, y))
        .collect();
    Sample {
        width,
        height,
        rgba,
    }
}

pub fn hash(x: u32, y: u32) -> u32 {
    let mixed =
        (x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77)).wrapping_add(0x1656_67b1);
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
    mixed ^ (mixed >> 13)
}

pub fn flat(width: u32, height: u32, colour: [u8; 4]) -> Sample {
    sample(width, height, |_, _| colour)
}

pub fn interface(width: u32, height: u32) -> Sample {
    sample(width, height, |x, y| {
        let line = y / 20;
        let written = x % 240 < 40 + hash(line, 7) % 180 && (4..14).contains(&(y % 20));
        match (x % 240 < 3, written && hash(x / 2, y / 2).is_multiple_of(3)) {
            (true, _) => [57, 134, 229, 255],
            (_, true) => [241, 243, 247, 255],
            _ => [23, 28, 36, 255],
        }
    })
}

pub fn gradient(width: u32, height: u32) -> Sample {
    sample(width, height, |x, y| {
        let step = |at: u32, length: u32| (at * 255 / length) as u8;
        [step(x, width), step(y, height), ((x + y) * 2) as u8, 255]
    })
}

pub fn photo(width: u32, height: u32) -> Sample {
    sample(width, height, |x, y| {
        let wave = ((x as f32 / 37.0).sin() + (y as f32 / 53.0).cos()) * 50.0 + 128.0;
        let grain = |salt: u32| (hash(x, y ^ (salt << 20)) % 17) as f32 - 8.0;
        let value = |tint: f32, salt: u32| (wave * tint + grain(salt)) as u8;
        [value(1.0, 1), value(0.9, 2), value(0.7, 3), 255]
    })
}

pub fn collage(width: u32, height: u32, grain: u32) -> Sample {
    sample(width, height, |x, y| {
        let [dot, r, g, b] = hash(x, y).to_le_bytes();
        if x < grain {
            let wave = (x as f32 / 37.0).sin() * 50.0 + 128.0;
            [r, g, b].map(|value| (wave + f32::from(value % 17)) as u8)
        } else {
            [dot & 1, dot >> 1 & 1, dot >> 2 & 1].map(|bit| bit * 255)
        }
        .into_iter()
        .chain([255])
        .collect::<Vec<u8>>()
        .try_into()
        .unwrap_or_default()
    })
}

pub fn noise(width: u32, height: u32, opaque: bool) -> Sample {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut rgba = Vec::new();
    while rgba.len() < (width * height * 4) as usize {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let solid = if opaque { 0xff00_0000_ff00_0000 } else { 0 };
        rgba.extend((state | solid).to_le_bytes());
    }
    Sample {
        width,
        height,
        rgba,
    }
}

pub fn logo(side: u32) -> Sample {
    sample(side, side, |x, y| {
        let half = side as f32 / 2.0;
        let distance = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half);
        let edge = ((half * 0.8 - distance) * 255.0).clamp(0.0, 255.0) as u8;
        [57, 134, (y * 255 / side) as u8, edge]
    })
}

pub fn corners(width: u32, height: u32, colours: [[u8; 3]; 4]) -> Sample {
    sample(width, height, |x, y| {
        let index = usize::from(x >= width / 2) + 2 * usize::from(y >= height / 2);
        let [r, g, b] = colours[index];
        [r, g, b, 255]
    })
}

impl Sample {
    pub fn rgb(&self) -> Vec<u8> {
        let (pixels, _) = self.rgba.as_chunks::<4>();
        pixels.iter().flat_map(|&[r, g, b, _]| [r, g, b]).collect()
    }

    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let index = ((y * self.width + x) * 4) as usize;
        [0, 1, 2, 3].map(|channel| self.rgba[index + channel])
    }
}

pub fn difference(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let total: u64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    total as f64 / a.len() as f64
}
