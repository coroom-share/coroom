use coroom_codec::{PixelFormat, RawFrame};

pub const WIDTH: u32 = 1920;
pub const HEIGHT: u32 = 1080;
pub const FPS: u32 = 60;
pub const PHASE: u64 = 150;
pub const PHASES: [&str; 4] = ["still", "motion", "particles", "still"];

pub struct Rng(pub u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

pub fn frame(frame_id: u64, rng: &mut Rng) -> RawFrame {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let phase = (frame_id / PHASE) as usize;
    let shift = match phase {
        1 | 2 => (frame_id - PHASE) as usize * 6,
        _ => 0,
    };
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let at = (y * w + x) * 4;
            let xs = x + shift;
            let stripe = if (y / 3) % 7 == 0 && (xs / 5) % 3 != 0 {
                60
            } else {
                0
            };
            let r = ((xs * 200 / w) as u8).saturating_add(stripe);
            let g = ((y * 200 / h) as u8).saturating_add(stripe);
            let b = (((xs + y) / 6) % 200) as u8;
            data[at..at + 4].copy_from_slice(&[b, g, r, 255]);
        }
    }
    if phase == 2 {
        particles(&mut data, (w, h), rng);
    }
    RawFrame::cpu(
        frame_id,
        (WIDTH, HEIGHT),
        PixelFormat::Bgra,
        WIDTH * 4,
        data,
    )
}

fn particles(data: &mut [u8], (w, h): (usize, usize), rng: &mut Rng) {
    for by in (0..h).step_by(16) {
        for bx in (0..w).step_by(16) {
            if rng.next() % 10 >= 4 {
                continue;
            }
            for y in by..(by + 16).min(h) {
                for x in bx..(bx + 16).min(w) {
                    let at = (y * w + x) * 4;
                    let v = rng.next();
                    data[at..at + 3].copy_from_slice(&[v as u8, (v >> 8) as u8, (v >> 16) as u8]);
                }
            }
        }
    }
}

pub fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let mse = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| {
            let d = f64::from(x) - f64::from(y);
            d * d
        })
        .sum::<f64>()
        / a.len() as f64;
    if mse == 0.0 {
        99.0
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    }
}
