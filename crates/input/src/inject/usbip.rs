use std::collections::{BTreeMap, VecDeque};
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use coroom_proto::hid;
use coroom_proto::input::{GamepadDevice, GamepadTransport};
use crossbeam_channel::{Receiver, Sender, unbounded};
use tracing::{debug, info, warn};

use crate::InputError;

#[cfg(test)]
mod tests;

mod attach;
mod model;
mod pad;
mod protocol;
mod serve;
pub use attach::free_ports;
use attach::*;
pub use model::UsbModel;
pub use pad::UsbPad;
use pad::*;
pub use protocol::{Command, Reply, Submit, read_command, ret_submit, ret_unlink};
use serve::*;

pub const VHCI_PATH: &str = "/sys/devices/platform/vhci_hcd.0";

pub const VHCI_HELP: &str = "for gamepads whose driver only accepts a real USB device (Logitech \
     wheels, for example) coroom attaches them as virtual USB with the vhci-hcd module: \
     run setup-vhci.sh once, shipped in the Flatpak and in tools/ (the README says how; \
     it loads the module and grants the permission). Meanwhile the gamepad goes on the virtual bus, without \
     the functions of that driver";

const READ_ONLY_HELP: &str = "in this environment /sys is read-only (coroom runs in Flatpak) and \
     the host helper that attaches virtual USB devices is missing: run \
     setup-vhci.sh once, shipped in the Flatpak (the README says how). Meanwhile the gamepad goes on the \
     virtual bus, without the functions of its driver";

pub const HELPER_SOCKET: &str = "coroom-vhci/attach.sock";

const ATTACH_TRIES: usize = 3;

const EBUSY: i32 = 16;

const HELPER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

const CMD_SUBMIT: u32 = 1;
const CMD_UNLINK: u32 = 2;
const RET_SUBMIT: u32 = 3;
const RET_UNLINK: u32 = 4;

pub const HEADER: usize = 48;

const DIR_IN: u32 = 1;

const EPIPE: i32 = -32;
const ECONNRESET: i32 = -104;

const SPEED_FULL: u32 = 2;
const SPEED_HIGH: u32 = 3;

const BCD_HID: u16 = 0x0111;

const MAX_QUEUED: usize = 64;

const PRODUCT_STRING: u8 = 1;
