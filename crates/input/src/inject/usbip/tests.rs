use super::protocol::*;
use super::*;

mod attach;
mod kernel;

fn wheel() -> GamepadDevice {
    GamepadDevice {
        name: "Sample wheel".into(),
        vendor: 0x046d,
        product: 0xc294,
        version: 0x1350,
        bus: 3,
        transport: GamepadTransport::Hid {
            descriptor: vec![
                0x05, 0x01, 0x09, 0x04, 0xa1, 0x01, 0x15, 0x00, 0x27, 0xff, 0xff, 0x00, 0x00, 0x75,
                0x10, 0x95, 0x01, 0x09, 0x30, 0x81, 0x02, 0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15,
                0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x06, 0x00, 0xff, 0x09, 0x02,
                0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x07, 0x91, 0x02, 0xc0,
            ],
            features: vec![(0, vec![0, 0xaa, 0xbb])],
        },
    }
}

fn setup(kind: u8, request: u8, value: u16, length: u16) -> [u8; 8] {
    let [v_lo, v_hi] = value.to_le_bytes();
    let [l_lo, l_hi] = length.to_le_bytes();
    [kind, request, v_lo, v_hi, 0, 0, l_lo, l_hi]
}

fn data(reply: Reply) -> Vec<u8> {
    match reply {
        Reply::Data(data) => data,
        other => panic!("data was expected: {other:?}"),
    }
}

#[test]
fn the_device_descriptor_carries_the_real_identity() {
    let model = UsbModel::new(&wheel()).unwrap();
    let device = data(model.control(setup(0x80, 6, 0x0100, 18), &[], None).0);
    assert_eq!(device.len(), 18);
    assert_eq!(&device[8..14], &[0x6d, 0x04, 0x94, 0xc2, 0x50, 0x13]);
    let first = data(model.control(setup(0x80, 6, 0x0100, 8), &[], None).0);
    assert_eq!(first, device[..8]);
    assert_eq!(model.speed(), SPEED_FULL);
}

#[test]
fn the_configuration_declares_one_hid_interface_with_its_endpoints() {
    let model = UsbModel::new(&wheel()).unwrap();
    let config = data(model.control(setup(0x80, 6, 0x0200, 255), &[], None).0);
    let total = usize::from(u16::from_le_bytes([config[2], config[3]]));
    assert_eq!(config.len(), total);
    assert_eq!(total, 9 + 9 + 9 + 7 + 7);
    assert_eq!(&config[9..14], &[9, 4, 0, 0, 2]);
    assert_eq!(config[14], 3);
    assert_eq!(&config[18..20], &[9, 0x21]);
    let report_len = usize::from(u16::from_le_bytes([config[25], config[26]]));
    assert_eq!(report_len, 54);
    assert_eq!(&config[27..30], &[7, 5, 0x81]);
    assert_eq!(&config[34..37], &[7, 5, 0x01]);
    let report = data(model.control(setup(0x81, 6, 0x2200, 54), &[], None).0);
    assert_eq!(report.len(), 54);
    assert_eq!(report[0], 0x05);
}

#[test]
fn the_product_string_is_the_whole_name() {
    let model = UsbModel::new(&wheel()).unwrap();
    let langs = data(model.control(setup(0x80, 6, 0x0300, 255), &[], None).0);
    assert_eq!(langs, [4, 3, 0x09, 0x04]);
    let product = data(model.control(setup(0x80, 6, 0x0301, 255), &[], None).0);
    let units: Vec<u16> = product[2..]
        .chunks(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    assert_eq!(String::from_utf16(&units).unwrap(), "Sample wheel");
    assert_eq!(usize::from(product[0]), product.len());
}

#[test]
fn output_reports_reach_the_guest_with_their_number_in_front() {
    let model = UsbModel::new(&wheel()).unwrap();
    let command = [0xf8, 0x09, 0x05, 0x01, 0x01, 0x00, 0x00];
    let (reply, output) = model.control(setup(0x21, 9, 0x0200, 7), &command, None);
    assert_eq!(reply, Reply::Ack);
    let mut expected = vec![0];
    expected.extend_from_slice(&command);
    assert_eq!(output, Some(expected.clone()));
    assert_eq!(model.interrupt_out(&command), expected);
    assert_eq!(
        model.control(setup(0x21, 9, 0x0300, 2), &[1, 2], None),
        (Reply::Ack, None)
    );
}

#[test]
fn get_report_answers_with_what_the_guest_read() {
    let model = UsbModel::new(&wheel()).unwrap();
    let feature = data(model.control(setup(0xa1, 1, 0x0300, 64), &[], None).0);
    assert_eq!(feature, [0xaa, 0xbb]);
    assert_eq!(
        model.control(setup(0xa1, 1, 0x0100, 64), &[], None).0,
        Reply::Stall
    );
    let input = data(
        model
            .control(setup(0xa1, 1, 0x0100, 64), &[], Some(&[1, 2, 3]))
            .0,
    );
    assert_eq!(input, [1, 2, 3]);
    assert_eq!(
        model.control(setup(0x80, 6, 0x0600, 10), &[], None).0,
        Reply::Stall
    );
}

#[test]
fn the_helper_replies_are_read() {
    assert_eq!(parse_helper_reply("ok 3\n"), Ok(3));
    assert_eq!(
        parse_helper_reply("error vhci-hcd has no free ports\n"),
        Err("vhci-hcd has no free ports".to_owned())
    );
    assert!(parse_helper_reply("").is_err());
    assert!(parse_helper_reply("ok three").is_err());
    assert!(parse_helper_reply("hello").is_err());
}

#[test]
fn the_first_free_usb2_port_is_used() {
    let status = "hub port sta spd dev      sockfd local_busid\n\
                  hs  0000 006 002 00010002 000005 1-1\n\
                  hs  0001 004 000 00000000 000000 0-0\n\
                  ss  0008 004 000 00000000 000000 0-0\n";
    assert_eq!(free_ports(status), vec![1]);
    let full = "hub port sta spd dev      sockfd local_busid\n\
                hs  0000 006 002 00010002 000005 1-1\n\
                ss  0008 004 000 00000000 000000 0-0\n";
    assert!(free_ports(full).is_empty());
}
