use std::sync::OnceLock;

pub const REPORTS: u32 = 32;

pub const OUTPUTS: u32 = 64;

pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("COROOM_HID_TRACE").is_ok_and(|value| !value.is_empty() && value != "0")
    })
}

#[macro_export]
macro_rules! hid_trace {
    ($($arg:tt)*) => {
        if $crate::hidtrace::enabled() {
            ::tracing::info!(target: "coroom::hid", $($arg)*);
        }
    };
}

pub fn hex(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 3);
    for (i, byte) in data.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn hash(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

pub fn fingerprint(data: &[u8]) -> String {
    format!("{:016x}", hash(data))
}

pub fn usb_revision<'a>(ids: impl IntoIterator<Item = &'a str>) -> Option<u16> {
    ids.into_iter().find_map(|id| {
        let upper = id.to_ascii_uppercase();
        let at = upper.find("REV_")? + 4;
        let digits = upper.get(at..at + 4)?;
        u16::from_str_radix(digits, 16).ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_shown_in_hex() {
        assert_eq!(hex(&[0xf8, 0x0a, 0x00]), "f8 0a 00");
        assert_eq!(hex(&[]), "");
    }

    #[test]
    fn the_fingerprint_tells_descriptors_apart() {
        assert_eq!(fingerprint(&[]), "cbf29ce484222325");
        assert_ne!(fingerprint(&[1, 2]), fingerprint(&[2, 1]));
    }

    #[test]
    fn the_usb_revision_is_read_from_the_hardware_ids() {
        assert_eq!(
            usb_revision([
                "USB\\VID_046D&PID_C24F&REV_0111&MI_00",
                "USB\\VID_046D&PID_C24F"
            ]),
            Some(0x0111)
        );
        assert_eq!(usb_revision(["HID\\VID_046D&PID_C24F"]), None);
        assert_eq!(
            usb_revision(["usb\\vid_046d&pid_c294&rev_1350"]),
            Some(0x1350)
        );
    }
}
