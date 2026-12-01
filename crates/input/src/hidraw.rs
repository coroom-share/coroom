use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use coroom_proto::hid::{self, HidSummary};

use crate::InputError;

#[cfg(test)]
mod tests;

mod device;
pub use device::HidrawDevice;

pub const SYS_HIDRAW: &str = "/sys/class/hidraw";

pub const SYS_INPUT: &str = "/sys/class/input";

pub const HIDRAW_HELP: &str = "cannot read the gamepad raw (/dev/hidraw*) and it goes converted; \
     install your distribution's udev rules for game controllers or add one for your gamepad, for \
     example `KERNEL==\"hidraw*\", ATTRS{idVendor}==\"2dc8\", TAG+=\"uaccess\"`, and \
     reconnect it";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidrawInfo {
    pub node: PathBuf,
    pub name: String,
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
    pub descriptor: Vec<u8>,
    pub summary: HidSummary,
}

fn parse_hid_id(value: &str) -> Option<(u16, u16, u16)> {
    let mut parts = value.trim().split(':');
    let bus = u32::from_str_radix(parts.next()?, 16).ok()?;
    let vendor = u32::from_str_radix(parts.next()?, 16).ok()?;
    let product = u32::from_str_radix(parts.next()?, 16).ok()?;
    Some((bus as u16, vendor as u16, product as u16))
}

fn uevent(dir: &Path) -> Option<(u16, u16, u16, String)> {
    let text = std::fs::read_to_string(dir.join("device/uevent")).ok()?;
    let (mut id, mut name) = (None, String::new());
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("HID_ID=") {
            id = parse_hid_id(value);
        } else if let Some(value) = line.strip_prefix("HID_NAME=") {
            name = value.to_owned();
        }
    }
    let (bus, vendor, product) = id?;
    Some((bus, vendor, product, name))
}

fn version(dir: &Path) -> u16 {
    std::fs::read_dir(dir.join("device/input"))
        .ok()
        .and_then(|entries| {
            entries.flatten().find_map(|entry| {
                let text = std::fs::read_to_string(entry.path().join("id/version")).ok()?;
                u16::from_str_radix(text.trim(), 16).ok()
            })
        })
        .unwrap_or(0)
}

pub fn find(
    sys: &Path,
    dev: &Path,
    vendor: u16,
    product: u16,
    used: &[PathBuf],
) -> Option<HidrawInfo> {
    let mut entries: Vec<_> = std::fs::read_dir(sys).ok()?.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    entries.into_iter().find_map(|entry| {
        let dir = entry.path();
        let node = dev.join(entry.file_name());
        if used.contains(&node) {
            return None;
        }
        let (bus, v, p, name) = uevent(&dir)?;
        if (v, p) != (vendor, product) {
            return None;
        }
        let descriptor = std::fs::read(dir.join("device/report_descriptor")).ok()?;
        let summary = hid::parse(&descriptor).ok()?;
        if !summary.has_controller() {
            return None;
        }
        Some(HidrawInfo {
            node,
            name,
            bus,
            vendor,
            product,
            version: version(&dir),
            descriptor,
            summary,
        })
    })
}

pub fn is_xpad(sys: &Path, vendor: u16, product: u16) -> bool {
    let Ok(entries) = std::fs::read_dir(sys) else {
        return false;
    };
    let hex = |path: PathBuf| {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| u16::from_str_radix(text.trim(), 16).ok())
    };
    entries.flatten().any(|entry| {
        let dir = entry.path();
        hex(dir.join("id/vendor")) == Some(vendor)
            && hex(dir.join("id/product")) == Some(product)
            && std::fs::read_link(dir.join("device/driver"))
                .ok()
                .and_then(|driver| driver.file_name().map(|name| name == "xpad"))
                .unwrap_or(false)
    })
}
