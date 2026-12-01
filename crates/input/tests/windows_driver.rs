#![cfg(all(target_os = "windows", feature = "windows-vhid"))]
#![allow(unsafe_code)]

use std::thread::sleep;
use std::time::{Duration, Instant};

use coroom_input::inject::windows_vhid::{self, DriverHandle, Target, XBOX360_PRODUCT};
use coroom_input::{GamepadButton, GuestId, InputError, InputEvent, Rumble};
use coroom_proto::input::{GamepadDevice, GamepadTransport};
use hidapi::{HidApi, HidDevice};
use windows::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD_A, XINPUT_STATE, XINPUT_VIBRATION, XInputGetState, XInputSetState,
};

const GUEST: GuestId = GuestId(1);

const TEST_VENDOR: u16 = 0x1209;
const TEST_PRODUCT: u16 = 0x0001;

const DESCRIPTOR: &[u8] = &[
    0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0x85, 0x01, 0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15, 0x00,
    0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x05, 0x01, 0x09, 0x30, 0x15, 0x00, 0x26, 0xFF,
    0x00, 0x75, 0x08, 0x95, 0x01, 0x81, 0x02, 0x85, 0x05, 0x06, 0x00, 0xFF, 0x09, 0x01, 0x15, 0x00,
    0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x03, 0x91, 0x02, 0x85, 0x02, 0x09, 0x02, 0x95, 0x03, 0xB1,
    0x02, 0xC0,
];

fn wait_for<T>(what: &str, limit: Duration, mut probe: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(Instant::now() < deadline, "it did not arrive: {what}");
        sleep(Duration::from_millis(100));
    }
}

fn hid_pad(vendor: u16, product: u16) -> Option<HidDevice> {
    let api = HidApi::new().ok()?;
    let info = api.device_list().find(|info| {
        info.vendor_id() == vendor
            && info.product_id() == product
            && info.usage_page() == 0x01
            && info.usage() == 0x05
    })?;
    info.open_device(&api).ok()
}

fn xinput_pads() -> Vec<(u32, XINPUT_STATE)> {
    (0..4)
        .filter_map(|index| {
            let mut state = XINPUT_STATE::default();
            let result = unsafe { XInputGetState(index, &mut state) };
            (result == 0).then_some((index, state))
        })
        .collect()
}

fn raw_device() -> GamepadDevice {
    GamepadDevice {
        name: "coroom test gamepad".to_owned(),
        vendor: TEST_VENDOR,
        product: TEST_PRODUCT,
        version: 0x0100,
        bus: 3,
        transport: GamepadTransport::Hid {
            descriptor: DESCRIPTOR.to_vec(),
            features: vec![(2, vec![2, 7, 8, 9])],
        },
    }
}

#[test]
#[ignore = "needs the coroomvhid driver installed (driver.yml, test job)"]
fn the_installed_driver_creates_raw_xbox_and_generic_pads() {
    let device = DriverHandle::open().expect("the installed driver");
    let xusb = windows_vhid::VhidDevice::xusb_slots(&device);
    println!("installed Xbox 360: {xusb:?}");
    assert_eq!(xusb, vec![0, 1, 2, 3]);
    assert!(
        xinput_pads().is_empty(),
        "unused, XInput sees no coroom Xbox 360: {:?}",
        xinput_pads().iter().map(|(i, _)| i).collect::<Vec<_>>()
    );

    match DriverHandle::open() {
        Err(InputError::Backend(text)) | Err(InputError::GamepadUnavailable(text)) => {
            println!("second client: {text}");
            assert!(text.contains("another program"), "{text}");
        }
        other => panic!("a second client should not be able to open it: {other:?}"),
    }

    let mut pads = windows_vhid::VhidGamepads::with_device(device).expect("gamepads");

    pads.assign(1).expect("slot 1");
    assert_eq!(pads.targets()[&1], Target::Xusb(0));
    let (index, _) = wait_for("the Xbox 360 in XInput", Duration::from_secs(10), || {
        xinput_pads().into_iter().next()
    });
    println!("XInput: index {index}");
    pads.inject(
        &InputEvent::GamepadButton {
            slot: 1,
            button: GamepadButton::A,
            pressed: true,
        },
        GUEST,
    )
    .expect("A");
    wait_for("A pressed in XInput", Duration::from_secs(20), || {
        xinput_pads()
            .into_iter()
            .find(|(i, state)| *i == index && state.Gamepad.wButtons.contains(XINPUT_GAMEPAD_A))
    });

    let vibrate = |left: u16, right: u16| {
        let vibration = XINPUT_VIBRATION {
            wLeftMotorSpeed: left,
            wRightMotorSpeed: right,
        };
        let result = unsafe { XInputSetState(index, &vibration) };
        assert_eq!(result, 0, "XInputSetState");
    };
    vibrate(0xC000, 0x4000);
    let rumble = wait_for("the rumble", Duration::from_secs(10), || {
        pads.take_rumble().into_iter().last()
    });
    assert_eq!(rumble, (1, Rumble::new(0xC0C0, 0x4040)));
    vibrate(0, 0);
    let rumble = wait_for("the stop", Duration::from_secs(10), || {
        pads.take_rumble().into_iter().last()
    });
    assert_eq!(rumble, (1, Rumble::OFF));

    pads.assign(2).expect("slot 2");
    pads.connect_raw(2, &raw_device()).expect("as is");
    assert_eq!(pads.targets()[&2], Target::Hid(1));
    let hid = wait_for("the raw gamepad in HID", Duration::from_secs(15), || {
        hid_pad(TEST_VENDOR, TEST_PRODUCT)
    });
    println!(
        "HID: {:?}",
        hid.get_device_info().map(|info| info.path().to_owned())
    );

    let mut feature = [0u8; 4];
    feature[0] = 2;
    let len = hid.get_feature_report(&mut feature).expect("feature 2");
    assert_eq!(&feature[..len], &[2, 7, 8, 9]);

    pads.raw_report(2, &[1, 0x81, 0x40]).expect("report");
    let mut buffer = [0u8; 16];
    let read = wait_for("the input report", Duration::from_secs(20), || {
        match hid.read_timeout(&mut buffer, 200) {
            Ok(len) if len > 0 && buffer[0] == 1 && buffer[1] == 0x81 => Some(len),
            _ => {
                let _ = pads.raw_report(2, &[1, 0x81, 0x40]);
                None
            }
        }
    });
    assert_eq!(&buffer[..read], &[1, 0x81, 0x40]);

    hid.write(&[5, 0x40, 0x41, 0x42]).expect("output");
    let outputs = wait_for("the output", Duration::from_secs(20), || {
        let outputs = pads.take_outputs();
        (!outputs.is_empty()).then_some(outputs)
    });
    assert_eq!(outputs, vec![(2, vec![5, 0x40, 0x41, 0x42])]);

    drop(hid);
    pads.disconnect_raw(2).expect("converted");
    assert!(matches!(pads.targets()[&2], Target::Xusb(_)));
    wait_for("the HID going away", Duration::from_secs(10), || {
        hid_pad(TEST_VENDOR, TEST_PRODUCT).is_none().then_some(())
    });

    for slot in 3..=5 {
        pads.assign(slot).expect("slot");
    }
    assert_eq!(pads.targets()[&5], Target::Hid(4));
    wait_for("the generic gamepad", Duration::from_secs(15), || {
        hid_pad(0, 0)
    });
    assert_eq!(xinput_pads().len(), 4, "the four Xbox 360 in XInput");

    drop(pads);
    wait_for("nothing left", Duration::from_secs(15), || {
        (xinput_pads().is_empty() && hid_pad(0, 0).is_none()).then_some(())
    });
    assert_eq!(XBOX360_PRODUCT, 0x028E);
}
