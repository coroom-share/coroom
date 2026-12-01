use super::*;

#[cfg(all(target_os = "linux", feature = "linux-portal"))]
pub(super) mod platform {
    use std::path::Path;

    use crate::InputError;
    use crate::gamepad::PadNote;
    use crate::hidraw;
    pub use crate::hidraw::{HIDRAW_HELP as HELP, HidrawInfo as Info};

    pub const NO_ACCESS: PadNote = PadNote::NoPermission;

    pub const WRITE_HELP: &str = "check that your user can write to its /dev/hidraw* \
         (udev rules) and that no other program is sending it its own";

    impl crate::gamepad::OutputWriter for Device {
        fn write_output(&mut self, data: &[u8]) -> Result<(), InputError> {
            Device::write_output(self, data)
        }
    }

    pub fn find(vendor: u16, product: u16) -> Option<Info> {
        hidraw::find(
            Path::new(hidraw::SYS_HIDRAW),
            Path::new("/dev"),
            vendor,
            product,
            &[],
        )
    }

    pub fn is_xinput(vendor: u16, product: u16) -> bool {
        hidraw::is_xpad(Path::new(hidraw::SYS_INPUT), vendor, product)
    }

    pub type Device = hidraw::HidrawDevice;

    pub fn open(info: &Info) -> Result<Device, InputError> {
        Device::open(&info.node)
    }

    pub fn snapshot() -> Vec<(u16, u16, String)> {
        Vec::new()
    }
}

#[cfg(target_os = "windows")]
pub(super) mod platform {
    use crate::InputError;
    use crate::gamepad::PadNote;
    use crate::hidwin;
    pub use crate::hidwin::{
        HIDWIN_HELP as HELP, HidwinInfo as Info, controllers, find, is_xinput, snapshot,
    };

    pub const NO_ACCESS: PadNote = PadNote::HeldElsewhere;

    pub const WRITE_HELP: &str = "if another app that manages controllers is open on this \
         machine, close it (it may have the gamepad in use or send it its own) and reconnect it";

    pub const RUMBLE_HELP: &str = "on Windows only Xbox and compatible gamepads vibrate this \
         way; with another one, try \"As is\" if possible";

    impl crate::gamepad::OutputWriter for Device {
        fn write_output(&mut self, data: &[u8]) -> Result<(), InputError> {
            Device::write_output(self, data)
        }
    }

    pub type Device = hidwin::HidwinDevice;

    pub fn open(info: &Info) -> Result<Device, InputError> {
        Device::open(info)
    }
}

pub(super) struct RawPad {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) thread: Option<JoinHandle<()>>,
    pub(super) outputs: Option<PadOutputs>,
    pub(super) hid: bool,
    pub(super) declared: Arc<Mutex<Option<PadData>>>,
    pub(super) dead: Arc<AtomicBool>,
    pub(super) xinput: Option<XShared>,
}

pub(super) const RAW_DIED: &str = "the raw reading of the gamepad broke on the guest machine";

pub(super) const RAW_RETRIES: u32 = 2;

pub(super) const HID_SCAN: Duration = Duration::from_secs(2);

#[cfg(any(
    all(target_os = "linux", feature = "linux-portal"),
    target_os = "windows"
))]
pub(super) type HidSeen = std::collections::BTreeSet<(u16, u16, String)>;

pub(super) fn declare_converted(
    link: &Arc<dyn PadLink>,
    slot: u8,
    key: &PadKey,
    reason: PadNote,
) -> RawPad {
    let declared = PadData::Device {
        slot,
        device: GamepadDevice {
            name: key.name.clone(),
            vendor: key.vendor,
            product: key.product,
            version: 0,
            bus: 3,
            transport: GamepadTransport::Converted {
                reason: reason.wire().to_owned(),
            },
        },
    };
    link.pad(declared.clone());
    RawPad {
        stop: Arc::new(AtomicBool::new(false)),
        thread: None,
        outputs: None,
        hid: false,
        declared: Arc::new(Mutex::new(Some(declared))),
        dead: Arc::new(AtomicBool::new(false)),
        xinput: None,
    }
}

impl Drop for RawPad {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct XShared {
    pub(super) reading: Arc<AtomicBool>,
    pub(super) moved: Arc<AtomicU64>,
}

impl XShared {
    pub(super) fn reading(&self) -> bool {
        self.reading.load(Ordering::Acquire)
    }
}
