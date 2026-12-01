use super::*;

mod requests;

fn device() -> GamepadDevice {
    GamepadDevice {
        name: "Example Pad Wireless Controller".into(),
        vendor: 0x2dc8,
        product: 0x6012,
        version: 0x0111,
        bus: 3,
        transport: GamepadTransport::Hid {
            descriptor: vec![0x05, 0x01, 0x09, 0x05],
            features: Vec::new(),
        },
    }
}

#[test]
#[ignore = "needs access to /dev/uhid (coroom udev rule) and hid-logitech in the kernel"]
fn a_pad_whose_driver_wants_real_usb_goes_on_the_virtual_bus() {
    let device = GamepadDevice {
        name: "Sample wheel".into(),
        vendor: 0x046d,
        product: 0xc24f,
        version: 0x8900,
        bus: 3,
        transport: GamepadTransport::Hid {
            descriptor: vec![
                0x05, 0x01, 0x09, 0x04, 0xa1, 0x01, 0x15, 0x00, 0x27, 0xff, 0xff, 0x00, 0x00, 0x75,
                0x10, 0x95, 0x01, 0x09, 0x30, 0x81, 0x02, 0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15,
                0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0xc0,
            ],
            features: Vec::new(),
        },
    };
    let pad = UhidPad::create(201, &device).expect("the gamepad over UHID");
    let (node, driver) = bound_driver("coroom/slot-201").expect("the HID device");
    assert!(
        node.starts_with("0006:046D:C24F."),
        "it goes on the virtual bus: {node}"
    );
    assert_eq!(driver.as_deref(), Some("hid-generic"));
    drop(pad);
    let mut usb = device.clone();
    usb.vendor = 0x2dc8;
    usb.product = 0x6012;
    let pad = UhidPad::create(202, &usb).expect("the gamepad over UHID");
    let (node, _) = bound_driver("coroom/slot-202").expect("the HID device");
    assert!(
        node.starts_with("0003:2DC8:6012."),
        "it stays on USB: {node}"
    );
    drop(pad);
}

#[test]
fn the_event_is_as_big_as_the_kernel_struct() {
    assert_eq!(EVENT_SIZE, 4376);
}

#[test]
fn create2_puts_each_field_at_its_offset() {
    let event = create2_event(&device(), "coroom/slot-1", &[0x05, 0x01, 0x09, 0x05]);
    assert_eq!(event.len(), EVENT_SIZE);
    assert_eq!(get_u32(&event, 0), UHID_CREATE2);
    assert!(event[4..].starts_with(b"Example Pad Wireless"));
    assert_eq!(event[4 + 127], 0, "NUL-terminated name");
    assert!(event[4 + 128..].starts_with(b"coroom/slot-1\0"));
    assert_eq!(get_u16(&event, 4 + 256), 4, "rd_size");
    assert_eq!(get_u16(&event, 4 + 258), 3, "USB bus");
    assert_eq!(get_u32(&event, 4 + 260), 0x2dc8);
    assert_eq!(get_u32(&event, 4 + 264), 0x6012);
    assert_eq!(get_u32(&event, 4 + 268), 0x0111);
    assert_eq!(&event[4 + 276..4 + 280], &[0x05, 0x01, 0x09, 0x05]);
}

#[test]
fn long_names_are_cut_on_a_character() {
    let mut long = device();
    long.name = "\u{f1}".repeat(100);
    let event = create2_event(&long, "", &[0x05]);
    let name = &event[4..4 + 128];
    let end = name.iter().position(|b| *b == 0).expect("zero");
    assert!(std::str::from_utf8(&name[..end]).is_ok());
    assert_eq!(end, 126);
}

#[test]
fn input2_and_replies_follow_the_header() {
    let input = input2_event(&[1, 2, 3]);
    assert_eq!(get_u32(&input, 0), UHID_INPUT2);
    assert_eq!(get_u16(&input, 4), 3);
    assert_eq!(&input[6..9], &[1, 2, 3]);

    let reply = get_report_reply(77, Ok(&[0x05, 9, 9]));
    assert_eq!(get_u32(&reply, 0), UHID_GET_REPORT_REPLY);
    assert_eq!(get_u32(&reply, 4), 77);
    assert_eq!(get_u16(&reply, 8), 0, "no error");
    assert_eq!(get_u16(&reply, 10), 3);
    assert_eq!(&reply[12..15], &[0x05, 9, 9]);
    let failed = get_report_reply(78, Err(EIO));
    assert_eq!(get_u16(&failed, 8), EIO);
    assert_eq!(get_u16(&failed, 10), 0);

    let set = set_report_reply(5, 0);
    assert_eq!(get_u32(&set, 0), UHID_SET_REPORT_REPLY);
    assert_eq!(get_u32(&set, 4), 5);
}
