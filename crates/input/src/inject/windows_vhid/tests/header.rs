use super::*;

fn header_defines() -> BTreeMap<String, String> {
    strip_c_comments(HEADER_SOURCE)
        .lines()
        .filter_map(|line| line.trim().strip_prefix("#define "))
        .filter_map(|rest| {
            let (name, value) = rest.trim().split_once(char::is_whitespace)?;
            Some((name.to_owned(), value.trim().to_owned()))
        })
        .collect()
}

fn header_number(defines: &BTreeMap<String, String>, name: &str) -> u32 {
    let value = defines
        .get(name)
        .unwrap_or_else(|| panic!("{name} missing in coroom_vhid.h"));
    match value.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).unwrap(),
        None => value.parse().unwrap_or_else(|_| panic!("{name} = {value}")),
    }
}

fn header_string(defines: &BTreeMap<String, String>, name: &str) -> String {
    let value = &defines[name];
    let inner = value
        .strip_prefix("L\"")
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or_else(|| panic!("{name} is not an L\"...\" literal"));
    inner.replace("\\\\", "\\")
}

const fn ctl_code(function: u32) -> u32 {
    (0x22 << 16) | (3 << 14) | (function << 2)
}

#[test]
fn the_constants_match_the_driver_header() {
    let defines = header_defines();
    let number = |name: &str| header_number(&defines, name);
    assert_eq!(number("COROOM_VHID_PROTOCOL_VERSION"), PROTOCOL_VERSION);
    assert_eq!(number("COROOM_VHID_MAX_PADS"), u32::from(DRIVER_PADS));
    assert_eq!(number("COROOM_VHID_XUSB_SLOTS"), u32::from(XUSB_SLOTS));
    assert_eq!(
        number("COROOM_VHID_MAX_DESCRIPTOR") as usize,
        hid::MAX_DESCRIPTOR
    );
    assert_eq!(number("COROOM_VHID_MAX_REPORT") as usize, MAX_REPORT);
    assert_eq!(MAX_REPORT, hid::MAX_REPORT_BYTES);
    assert_eq!(number("COROOM_VHID_MAX_FEATURES") as usize, MAX_FEATURES);
    assert_eq!(MAX_FEATURES, coroom_proto::input::MAX_FEATURES);
    assert_eq!(
        number("COROOM_VHID_MAX_FEATURE_BYTES") as usize,
        MAX_FEATURE_BYTES
    );
    assert_eq!(MAX_FEATURE_BYTES, coroom_proto::input::MAX_FEATURE_BYTES);
    assert_eq!(
        Duration::from_millis(u64::from(number("COROOM_VHID_WATCHDOG_MS"))),
        WATCHDOG
    );
    assert!(
        KEEPALIVE_INTERVAL * 3 < WATCHDOG,
        "the state repeats several times before the watchdog fires"
    );
    for (name, code, function) in [
        ("GET_INFO", ioctl::GET_INFO, 0x900),
        ("CREATE", ioctl::CREATE, 0x901),
        ("DESTROY", ioctl::DESTROY, 0x902),
        ("INPUT", ioctl::INPUT, 0x903),
        ("TAKE_OUTPUT", ioctl::TAKE_OUTPUT, 0x904),
        ("XUSB_ACTIVATE", ioctl::XUSB_ACTIVATE, 0x910),
        ("XUSB_DEACTIVATE", ioctl::XUSB_DEACTIVATE, 0x911),
        ("XUSB_STATE", ioctl::XUSB_STATE, 0x912),
        ("XUSB_RUMBLE", ioctl::XUSB_RUMBLE, 0x913),
    ] {
        assert_eq!(number(&format!("COROOM_VHID_IOCTL_{name}")), code, "{name}");
        assert_eq!(code, ctl_code(function), "{name}");
    }
    assert_eq!(number("COROOM_VHID_KIND_CONTROL"), u32::from(KIND_CONTROL));
    assert_eq!(number("COROOM_VHID_KIND_XUSB"), u32::from(KIND_XUSB));
    assert_eq!(
        number("COROOM_VHID_OUTPUT_REPORT"),
        u32::from(OUTPUT_REPORT)
    );
    assert_eq!(
        number("COROOM_VHID_OUTPUT_FEATURE"),
        u32::from(OUTPUT_FEATURE)
    );
    for (name, bytes) in [
        ("INFO", size::INFO),
        ("CREATE", size::CREATE),
        ("INPUT", size::INPUT),
        ("OUTPUT_HEADER", size::OUTPUT_HEADER),
        ("XUSB_ID", size::XUSB_ID),
        ("XUSB_STATE", size::XUSB_STATE),
        ("XUSB_RUMBLE", size::XUSB_RUMBLE),
    ] {
        assert_eq!(
            number(&format!("COROOM_VHID_{name}_SIZE")) as usize,
            bytes,
            "{name}"
        );
    }
    assert_eq!(
        number("COROOM_VHID_XBOX360_VENDOR_ID"),
        u32::from(XBOX360_VENDOR)
    );
    assert_eq!(
        number("COROOM_VHID_XBOX360_PRODUCT_ID"),
        u32::from(XBOX360_PRODUCT)
    );
    assert_eq!(
        header_string(&defines, "COROOM_VHID_HARDWARE_ID"),
        HARDWARE_ID
    );
    assert_eq!(
        header_string(&defines, "COROOM_VHID_XUSB_HARDWARE_ID"),
        XUSB_HARDWARE_ID
    );

    let text = header_string(&defines, "COROOM_VHID_INTERFACE_GUID");
    let hex: String = text.chars().filter(char::is_ascii_hexdigit).collect();
    assert_eq!(u128::from_str_radix(&hex, 16).unwrap(), INTERFACE_GUID);
    let define = DRIVER_SOURCE
        .split("DEFINE_GUID(GUID_DEVINTERFACE_COROOM_VHID,")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .expect("interface DEFINE_GUID in driver.h");
    let parts: Vec<u128> = define
        .split(',')
        .map(|part| u128::from_str_radix(part.trim().trim_start_matches("0x"), 16).unwrap())
        .collect();
    assert_eq!(parts.len(), 11);
    let mut guid = (parts[0] << 96) | (parts[1] << 80) | (parts[2] << 64);
    for (index, byte) in parts[3..].iter().enumerate() {
        guid |= byte << (56 - 8 * index);
    }
    assert_eq!(guid, INTERFACE_GUID);

    let inf: String = INF_SOURCE
        .lines()
        .map(|line| line.split(';').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(inf.contains(&format!("%ControlDesc% = CoroomControl, {HARDWARE_ID}")));
    assert!(inf.contains(&format!("%XusbDesc%    = CoroomXusb, {XUSB_HARDWARE_ID}")));
    assert!(inf.contains("Class       = System"));
    assert!(inf.contains("HKR,,\"LowerFilters\",0x00010008,\"vhf\""));
    assert!(inf.contains(&format!("HKR,,\"CoroomKind\",0x00010001,{KIND_CONTROL}")));
    assert!(inf.contains(&format!("HKR,,\"CoroomKind\",0x00010001,{KIND_XUSB}")));
    assert!(inf.contains("ServiceBinary      = %13%\\coroomvhid.dll"));
    assert!(
        !inf.contains(".sys = 1"),
        "the package carries no kernel drivers"
    );
    assert!(
        INF_SOURCE.contains("\"D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)\""),
        "the control one, only for SYSTEM, administrators and the interactive user"
    );

    let slot_value = header_string(&defines, "COROOM_VHID_SLOT_VALUE");
    assert!(DEVICES_SOURCE.contains(&format!("$CoroomHardwareId = '{HARDWARE_ID}'")));
    assert!(DEVICES_SOURCE.contains(&format!("$CoroomXusbHardwareId = '{XUSB_HARDWARE_ID}'")));
    assert!(DEVICES_SOURCE.contains(&format!("$CoroomSlotValue = '{slot_value}'")));
    assert!(DEVICES_SOURCE.contains(&format!("$CoroomXusbSlots = {XUSB_SLOTS}")));
    assert!(
        DEVICES_SOURCE.contains("$CoroomClassGuid = [Guid]'4d36e97d-e325-11ce-bfc1-08002be10318'"),
        "System class, that of the INF"
    );
    for script in [DEVICES_SOURCE, INSTALL_SOURCE] {
        let lower = script.to_lowercase();
        assert!(
            !lower.contains("bcdedit") && !lower.contains("testsigning"),
            "installing does not touch test signing"
        );
    }
}
