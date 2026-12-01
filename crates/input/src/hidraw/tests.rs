use super::device::*;
use super::*;

const PAD: &[u8] = &[
    0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x01, 0x81, 0x02, 0xC0,
];
const MOUSE: &[u8] = &[
    0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x75, 0x08, 0x95, 0x03, 0x81, 0x06, 0xC0,
];

fn node(sys: &Path, name: &str, id: &str, descriptor: &[u8], version: Option<&str>) {
    let device = sys.join(name).join("device");
    std::fs::create_dir_all(&device).unwrap();
    std::fs::write(
        device.join("uevent"),
        format!("DRIVER=hid-generic\nHID_ID={id}\nHID_NAME=Example Pad\n"),
    )
    .unwrap();
    std::fs::write(device.join("report_descriptor"), descriptor).unwrap();
    if let Some(version) = version {
        let input = device.join("input/input7/id");
        std::fs::create_dir_all(&input).unwrap();
        std::fs::write(input.join("version"), version).unwrap();
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("coroom-hidraw-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn hid_ids_are_parsed() {
    assert_eq!(
        parse_hid_id("0003:00002DC8:00006012"),
        Some((3, 0x2dc8, 0x6012))
    );
    assert_eq!(
        parse_hid_id("0005:0000054C:00000CE6\n"),
        Some((5, 0x054c, 0x0ce6))
    );
    assert_eq!(parse_hid_id("garbage"), None);
}

#[test]
fn the_controller_interface_of_the_right_pad_is_found() {
    let sys = temp("find");
    node(&sys, "hidraw0", "0003:0000045E:00000B12", PAD, None);
    node(&sys, "hidraw1", "0003:00002DC8:00006012", MOUSE, None);
    node(
        &sys,
        "hidraw2",
        "0003:00002DC8:00006012",
        PAD,
        Some("0111\n"),
    );
    let found = find(&sys, Path::new("/dev"), 0x2dc8, 0x6012, &[]).expect("pad");
    assert_eq!(found.node, PathBuf::from("/dev/hidraw2"));
    assert_eq!(found.name, "Example Pad");
    assert_eq!((found.bus, found.version), (3, 0x0111));
    assert_eq!(found.descriptor, PAD);
    assert!(found.summary.has_controller());
    assert_eq!(
        find(
            &sys,
            Path::new("/dev"),
            0x2dc8,
            0x6012,
            &[PathBuf::from("/dev/hidraw2")]
        ),
        None
    );
    assert_eq!(find(&sys, Path::new("/dev"), 0x1234, 0x5678, &[]), None);
    let _ = std::fs::remove_dir_all(&sys);
}

#[test]
fn wired_xbox_pads_are_told_by_their_driver() {
    let sys = temp("xpad");
    let input = sys.join("input3");
    std::fs::create_dir_all(input.join("id")).unwrap();
    std::fs::create_dir_all(input.join("device")).unwrap();
    std::fs::write(input.join("id/vendor"), "045e\n").unwrap();
    std::fs::write(input.join("id/product"), "028e\n").unwrap();
    let driver = sys.join("drivers/xpad");
    std::fs::create_dir_all(&driver).unwrap();
    std::os::unix::fs::symlink(&driver, input.join("device/driver")).unwrap();
    assert!(is_xpad(&sys, 0x045e, 0x028e));
    assert!(!is_xpad(&sys, 0x2dc8, 0x6012));
    let _ = std::fs::remove_dir_all(&sys);
}

#[test]
fn the_feature_opcode_matches_the_kernel_macro() {
    assert_eq!(
        u64::from(HIDIOCGFEATURE),
        (3u64 << 30) | (512 << 16) | (u64::from(b'H') << 8) | 7
    );
}
