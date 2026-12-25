mod pace;
mod rate;
mod shelf;
mod turn;
mod types;
mod vault;

use super::ImageId;

fn id(n: u8) -> ImageId {
    [n; 16]
}
