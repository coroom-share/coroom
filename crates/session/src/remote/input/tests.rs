mod declare;
mod loss;
mod packets;
mod pad_status;
mod pause;
mod stale;
mod texts;

use std::sync::Arc;
use std::time::Instant;

use coroom_input::InputEvent;
use coroom_input::inject::RecordingSink;
use coroom_transport::crypto::Identity;
use coroom_transport::proto::control::PadState as HostPad;
use coroom_transport::proto::input::{GamepadDevice, GamepadTransport, InputState, PadData};
use tokio::sync::mpsc::UnboundedReceiver;

use super::Job;
use super::normalized;
use super::worker::Worker;
use crate::latency::LatencyLedger;
use crate::remote::{Command, Core};
use crate::{GuestId, Permissions, Role};

#[test]
fn host_cursor_positions_are_normalized_to_the_frame() {
    assert_eq!(normalized(0, 1920), 0);
    assert_eq!(normalized(1920, 1920), u16::MAX);
    assert_eq!(normalized(960, 1920), 32768);
    assert_eq!(normalized(-50, 1920), 0);
    assert_eq!(normalized(5000, 1920), u16::MAX);
}

fn worker(sink: &RecordingSink) -> Worker {
    let core = Arc::new(Core::new(
        Role::Host,
        Identity::generate().expect("identity"),
        Arc::new(LatencyLedger::default()),
        true,
    ));
    Worker::new(core, Box::new(sink.clone()))
}

fn key(code: u16, pressed: bool) -> InputEvent {
    InputEvent::Key { code, pressed }
}

fn kbm() -> Permissions {
    Permissions {
        keyboard_mouse: true,
        ..Permissions::VIEW_ONLY
    }
}

fn pad_only(slot: u8) -> Permissions {
    Permissions {
        gamepad_slot: Some(slot),
        gamepad_raw: true,
        ..Permissions::VIEW_ONLY
    }
}

fn device(transport: GamepadTransport) -> GamepadDevice {
    GamepadDevice {
        name: "Example gamepad".to_owned(),
        vendor: 0x1234,
        product: 0x5678,
        version: 0,
        bus: 3,
        transport,
    }
}

fn declared(slot: u8, hid: bool) -> PadData {
    let descriptor = vec![
        0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x08, 0x81, 0x02, 0xC0,
    ];
    PadData::Device {
        slot,
        device: device(if hid {
            GamepadTransport::Hid {
                descriptor,
                features: Vec::new(),
            }
        } else {
            GamepadTransport::XInput
        }),
    }
}

fn commands(worker: &Worker) -> UnboundedReceiver<Command> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    *crate::remote::lock(&worker.core.commands) = Some(tx);
    rx
}

fn told(rx: &mut UnboundedReceiver<Command>) -> Vec<(u8, HostPad, Option<String>)> {
    let mut out = Vec::new();
    while let Ok(command) = rx.try_recv() {
        if let Command::GamepadStatus {
            slot, state, note, ..
        } = command
        {
            out.push((slot, state, note));
        }
    }
    out
}

fn packet(
    worker: &mut Worker,
    guest: GuestId,
    seq: u32,
    before: &InputState,
    events: Vec<InputEvent>,
) -> InputState {
    let next = worker
        .guests
        .get(&guest)
        .and_then(|state| state.edges.next)
        .unwrap_or(0);
    texts(worker, guest, seq, before, events, next)
}

fn texts(
    worker: &mut Worker,
    guest: GuestId,
    seq: u32,
    before: &InputState,
    events: Vec<InputEvent>,
    edge_seq: u16,
) -> InputState {
    let mut state = before.clone();
    for event in &events {
        state.apply(event);
    }
    worker.handle(Job::Packet {
        guest,
        seq,
        received: Instant::now(),
        queued_us: 120,
        network_us: Some(3_000),
        events,
        edge_seq,
        state: state.clone(),
        pads: Vec::new(),
    });
    state
}
