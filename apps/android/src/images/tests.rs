use coroom_session::codec::picture::{Format, Preview};
use coroom_session::remote::ChatImageId;

use super::*;

mod frames;
mod outbox;
mod view;

fn picture(format: Format) -> Picture {
    Picture {
        format,
        width: 1200,
        height: 800,
        bytes: vec![7; 16],
        preview: Preview {
            width: 1,
            height: 1,
            rgb: vec![0x11, 0x22, 0x33],
        },
    }
}

fn id(byte: u8) -> ChatImageId {
    ChatImageId([byte; 16])
}
