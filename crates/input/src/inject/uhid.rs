use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use coroom_proto::input::{GamepadDevice, GamepadTransport};
use crossbeam_channel::{Receiver, Sender, unbounded};
use tracing::{debug, info, warn};

use crate::InputError;

#[cfg(test)]
mod tests;

mod bind;
mod pad;
mod serve;
mod wire;
use bind::*;
pub use pad::UhidPad;
use pad::*;
use serve::*;
use wire::*;
pub use wire::{
    Request, create2_event, get_report_reply, input2_event, parse_request, set_report_reply,
};

pub const UHID_PATH: &str = "/dev/uhid";

pub const UHID_HELP: &str = "cannot open /dev/uhid for raw gamepads; add the udev rule \
     `KERNEL==\"uhid\", SUBSYSTEM==\"misc\", TAG+=\"uaccess\", \
     OPTIONS+=\"static_node=uhid\"` (for example in \
     /etc/udev/rules.d/60-coroom-uhid.rules), reload with `sudo udevadm control --reload && sudo \
     udevadm trigger` and log in again; meanwhile the gamepad goes converted";

pub const BUS_VIRTUAL: u16 = 0x06;

const BIND_WAIT: Duration = Duration::from_secs(2);

const NO_DRIVER_ON_USB: &str = "the host driver for this gamepad only accepts the real USB \
     device and it could not be attached as virtual USB: it goes on the virtual bus with hid-generic (axes and \
     buttons arrive; the wheel force and whatever only that driver does, not)";

const GONE: &str = "UHID: the raw gamepad stopped serving the host driver; its \
     rumble and lights no longer reach the guest";

pub const EVENT_SIZE: usize = 4 + CREATE2_SIZE;
const CREATE2_SIZE: usize = 276 + DATA_MAX;
const DATA_MAX: usize = 4096;

const UHID_DESTROY: u32 = 1;
const UHID_START: u32 = 2;
const UHID_STOP: u32 = 3;
const UHID_OPEN: u32 = 4;
const UHID_CLOSE: u32 = 5;
const UHID_OUTPUT: u32 = 6;
const UHID_GET_REPORT: u32 = 9;
const UHID_GET_REPORT_REPLY: u32 = 10;
const UHID_CREATE2: u32 = 11;
const UHID_INPUT2: u32 = 12;
const UHID_SET_REPORT: u32 = 13;
const UHID_SET_REPORT_REPLY: u32 = 14;

const FEATURE_REPORT: u8 = 0;
const OUTPUT_REPORT: u8 = 1;

const EIO: u16 = 5;

fn event(kind: u32) -> Vec<u8> {
    let mut out = vec![0u8; EVENT_SIZE];
    out[..4].copy_from_slice(&kind.to_ne_bytes());
    out
}

fn put_u16(out: &mut [u8], at: usize, value: u16) {
    out[at..at + 2].copy_from_slice(&value.to_ne_bytes());
}

fn put_u32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_ne_bytes());
}

fn get_u16(event: &[u8], at: usize) -> u16 {
    u16::from_ne_bytes([event[at], event[at + 1]])
}

fn get_u32(event: &[u8], at: usize) -> u32 {
    u32::from_ne_bytes([event[at], event[at + 1], event[at + 2], event[at + 3]])
}

fn put_text(out: &mut [u8], at: usize, len: usize, text: &str) {
    let mut end = text.len().min(len - 1);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    out[at..at + end].copy_from_slice(&text.as_bytes()[..end]);
}
