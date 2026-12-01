use super::bits::*;
use super::*;

mod converted;
mod descriptor;
mod header;
mod pacer;
mod raw;
mod report;
mod requests;
mod rumble;

mod fake;
mod parser;
use fake::*;
use parser::*;

const DESCRIPTOR_SOURCE: &str =
    include_str!("../../../../../drivers/windows-vhid/report_descriptor.inc");
const HEADER_SOURCE: &str = include_str!("../../../../../drivers/windows-vhid/coroom_vhid.h");
const INF_SOURCE: &str = include_str!("../../../../../drivers/windows-vhid/coroomvhid.inf");
const DEVICES_SOURCE: &str = include_str!("../../../../../drivers/windows-vhid/devices.ps1");
const DRIVER_SOURCE: &str = include_str!("../../../../../drivers/windows-vhid/driver.h");
const INSTALL_SOURCE: &str = include_str!("../../../../../drivers/windows-vhid/install.ps1");

const ONE: GuestId = GuestId(1);
const NO_KEEPALIVE: Duration = Duration::from_secs(3600);
const TWO: GuestId = GuestId(2);

fn strip_c_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("//") {
            rest = after.find('\n').map_or("", |end| &after[end..]);
        } else if let Some(after) = rest.strip_prefix("/*") {
            let end = after.find("*/").expect("unclosed comment");
            rest = &after[end + 2..];
            out.push(' ');
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

fn descriptor() -> Vec<u8> {
    descriptor_bytes(DESCRIPTOR_SOURCE)
}

fn descriptor_bytes(source: &str) -> Vec<u8> {
    strip_c_comments(source)
        .split(',')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| {
            let hex = token
                .strip_prefix("0x")
                .or_else(|| token.strip_prefix("0X"))
                .unwrap_or_else(|| panic!("\"{token}\" is not a hex byte"));
            assert_eq!(hex.len(), 2, "\"{token}\" must have two digits");
            u8::from_str_radix(hex, 16).unwrap()
        })
        .collect()
}

const GENERIC_DESKTOP: u16 = 0x01;
const BUTTON_PAGE: u16 = 0x09;
const USAGE_X: u16 = 0x30;
const USAGE_Y: u16 = 0x31;
const USAGE_Z: u16 = 0x32;
const USAGE_RX: u16 = 0x33;
const USAGE_RY: u16 = 0x34;
const USAGE_RZ: u16 = 0x35;
const USAGE_HAT: u16 = 0x39;

fn put(report: &mut [u8; REPORT_LEN], field: Field, value: i32) {
    assert!(
        (field.logical_min..=field.logical_max).contains(&value)
            || (field.usage == Some(USAGE_HAT) && value == i32::from(HAT_NULL)),
        "{value} out of the range of {field:?}"
    );
    for bit in 0..field.size {
        let at = field.bit + bit;
        let mask = 1u8 << (at % 8);
        if (value >> bit) & 1 == 1 {
            report[at / 8] |= mask;
        } else {
            report[at / 8] &= !mask;
        }
    }
}

const RAW_DESCRIPTOR: &[u8] = &[
    0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0x85, 0x01, 0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15, 0x00,
    0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x85, 0x05, 0x06, 0x00, 0xFF, 0x09, 0x01, 0x75,
    0x08, 0x95, 0x03, 0x91, 0x02, 0xC0,
];

fn raw_device(transport: GamepadTransport) -> GamepadDevice {
    GamepadDevice {
        name: "Test gamepad".to_owned(),
        vendor: 0x2DC8,
        product: 0x6012,
        version: 0x0114,
        bus: 3,
        transport,
    }
}
