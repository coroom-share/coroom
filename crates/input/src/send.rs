use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use coroom_crypto::input::{Channel, InputCipher};
use coroom_proto::input::{
    InputMessage, InputPacketRef, InputState, KEEPALIVE_IDLE, KEEPALIVE_PRESSED, MAX_EVENTS,
    MAX_PACKET_BYTES, MAX_PADS, PadData, datagram_header, stream_frame,
};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use tracing::debug;

use crate::{InputError, InputEvent};

#[cfg(test)]
mod tests;

mod batch;
mod datagram;
mod sender;
mod worker;
use batch::*;
pub use sender::InputSender;
use worker::*;

pub const BATCH_INTERVAL: Duration = Duration::from_millis(1);

pub const REPEATS: [Duration; 3] = [
    Duration::from_millis(3),
    Duration::from_millis(8),
    Duration::from_millis(20),
];

pub const REPORT_REPEATS: [Duration; 2] = [Duration::from_millis(6), Duration::from_millis(20)];

pub const MAX_EDGE_REPEATS: usize = MAX_EVENTS / 2;

pub const MAX_PAD_DATAGRAM_BYTES: usize = 800;

#[derive(Debug)]
enum Item {
    Event(InputEvent),
    Pad(PadData),
}

pub trait InputLink: Send + Sync {
    fn send_datagram(&self, datagram: Vec<u8>) -> Result<(), String>;
    fn send_stream(&self, frame: Vec<u8>) -> Result<(), String>;
    fn remote_clock_us(&self, at: Instant) -> Option<u64>;
}

#[derive(Debug, Default)]
pub struct SenderStats {
    events: AtomicU64,
    datagrams: AtomicU64,
    repeats: AtomicU64,
    messages: AtomicU64,
    bytes: AtomicU64,
    merged: AtomicU64,
    errors: AtomicU64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SenderSnapshot {
    pub events: u64,
    pub datagrams: u64,
    pub repeats: u64,
    pub messages: u64,
    pub bytes: u64,
    pub merged: u64,
    pub errors: u64,
}

impl SenderStats {
    pub fn snapshot(&self) -> SenderSnapshot {
        let load = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        SenderSnapshot {
            events: load(&self.events),
            datagrams: load(&self.datagrams),
            repeats: load(&self.repeats),
            messages: load(&self.messages),
            bytes: load(&self.bytes),
            merged: load(&self.merged),
            errors: load(&self.errors),
        }
    }
}
