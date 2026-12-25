mod admission;
mod arrival;
mod outgoing;
mod pace;
mod rate;
mod shelf;
mod turn;
mod types;
mod vault;

use coroom_codec::picture::{Picture, prepare_rgba};

use super::ImageId;

fn id(n: u8) -> ImageId {
    [n; 16]
}

fn sample() -> Picture {
    let rgba: Vec<u8> = (0..64u32 * 48)
        .flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 5) as u8, 90, 255])
        .collect();
    prepare_rgba(64, 48, &rgba).expect("picture")
}
