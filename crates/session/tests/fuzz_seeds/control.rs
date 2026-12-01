use coroom_session::transport::proto::control::{ControlMessage, PadState, SealedChat};
use coroom_session::transport::proto::media::Track;

use crate::common::{Seeds, chunks, frame};

fn sealed(epoch: u64, sender_leaf: u32, counter: u64, byte: u8, len: usize) -> SealedChat {
    SealedChat {
        epoch,
        sender_leaf,
        counter,
        ciphertext: vec![byte; len],
    }
}

pub fn control(seeds: &mut Seeds) {
    let control = [
        ControlMessage::Ping { t: 1 },
        ControlMessage::Pong { t: 1, t_recv: 2 },
        ControlMessage::Nack {
            track: Track::Video,
            group: 3,
            missing: vec![0, 2],
        },
        ControlMessage::KeyframeRequest { group: 9 },
        ControlMessage::TargetBitrate { kbps: 8_000 },
        ControlMessage::CursorShape {
            shape_id: 1,
            width: 2,
            height: 2,
            hotspot_x: 0,
            hotspot_y: 0,
            rgba: vec![255; 16],
        },
        ControlMessage::InputPermissions {
            keyboard_mouse: true,
            gamepad_slot: Some(1),
        },
        ControlMessage::HostFrameSize {
            width: 1920,
            height: 1080,
        },
        ControlMessage::Chat(sealed(2, 1, 0, 0x5a, 40)),
        ControlMessage::ChatHistory(sealed(2, 0, 1, 0xa5, 120)),
        ControlMessage::ChatClear(sealed(3, 0, 2, 0x3c, 16)),
        ControlMessage::VideoPaused { paused: true },
        ControlMessage::VideoPaused { paused: false },
        ControlMessage::GamepadStatus {
            slot: 1,
            state: PadState::Ready,
            note: None,
        },
        ControlMessage::GamepadStatus {
            slot: 2,
            state: PadState::Failed("cannot open /dev/uinput".to_owned()),
            note: Some("its descriptor does not declare a gamepad".to_owned()),
        },
        ControlMessage::Bye,
    ];
    let frames: Vec<Vec<u8>> = control.iter().map(frame).collect();
    seeds.write(
        "proto_control",
        "messages",
        &chunks(frames.iter().map(Vec::as_slice)),
    );
}
