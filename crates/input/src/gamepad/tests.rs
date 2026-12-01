use super::usb_name;

mod choice;
mod outputs;
mod readable;

#[test]
fn usb_names_are_formed_like_linux_does() {
    assert_eq!(
        usb_name(Some("Maker"), Some("Sample wheel")),
        "Maker Sample wheel"
    );
    assert_eq!(usb_name(None, Some("Gamepad")), "Gamepad");
    assert_eq!(usb_name(Some("Maker "), Some("")), "Maker");
    assert_eq!(usb_name(None, None), "");
}

use std::sync::{Arc, Mutex};

use super::*;

#[test]
fn xinput_collections_are_recognised() {
    assert!(is_xinput_path(
        br"\\?\HID#VID_045E&PID_028E&IG_00#8&2c5a4b1&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
    ));
    assert!(is_xinput_path(
        br"\\?\hid#vid_045e&pid_02ff&ig_00#9&1d0c6f2a&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
    ));
    assert!(!is_xinput_path(
        br"\\?\HID#VID_054C&PID_0CE6&MI_03#8&1a2b3c4&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
    ));
    assert!(!is_xinput_path(
        br"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002045e_PID&0b13#9&2c0e&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
    ));
}

#[test]
fn values_have_a_minimal_deadzone() {
    assert_eq!(stick_value(0.01), 0);
    assert_eq!(stick_value(-1.5), -i16::MAX);
    assert_eq!(stick_value(1.0), i16::MAX);
    assert_eq!(stick_value(f32::NAN), 0);
    assert_eq!(trigger_value(0.5), 16384);
    assert_eq!(trigger_value(-0.5), 0);
}

#[test]
fn axes_are_sent_only_when_they_change() {
    let mut filter = AxisFilter::default();
    filter.set(GamepadAxis::LeftX, 10);
    assert!(filter.take_changed().is_empty(), "below the threshold");
    filter.set(GamepadAxis::LeftX, 1000);
    filter.set(GamepadAxis::RightY, -2000);
    assert_eq!(
        filter.take_changed(),
        vec![(GamepadAxis::LeftX, 1000), (GamepadAxis::RightY, -2000)]
    );
    filter.set(GamepadAxis::LeftX, 1010);
    assert!(filter.take_changed().is_empty());
    filter.set(GamepadAxis::LeftX, 0);
    assert_eq!(filter.take_changed(), vec![(GamepadAxis::LeftX, 0)]);
    assert!(!filter.has_pending());

    let t0 = Instant::now();
    filter.set_at(GamepadAxis::RightX, 5000, t0);
    filter.set_at(GamepadAxis::RightX, 6000, t0 + Duration::from_millis(1));
    assert!(filter.has_pending());
    let mut seen = Vec::new();
    filter.drain_changed(|axis, value, at| seen.push((axis, value, at)));
    assert_eq!(seen, vec![(GamepadAxis::RightX, 6000, t0)]);
    filter.reset();
    assert!(!filter.has_pending());
    assert_eq!(filter.take_changed(), vec![]);
}

#[test]
fn the_choice_picks_the_pad_and_follows_hotplug() {
    let keys = |names: &[&str]| -> Vec<PadKey> {
        names
            .iter()
            .map(|name| PadKey {
                vendor: 1,
                product: 2,
                name: (*name).to_owned(),
            })
            .collect()
    };
    let pick = |choice: &PadChoice, pads: &[PadKey]| {
        pick_index(choice, pads.iter().map(|key| (key, PadLooks::Gamepad)))
    };
    let pads = keys(&["Example Pad", "DualSense"]);
    assert_eq!(pick(&PadChoice::Auto, &pads), Some(1));
    assert_eq!(pick(&PadChoice::Auto, &[]), None);
    let example = PadChoice::Pad(pads[0].clone());
    assert_eq!(pick(&example, &pads), Some(0));
    let only = keys(&["Example Pad"]);
    assert_eq!(pick(&PadChoice::Auto, &only), Some(0));
    assert_eq!(pick(&example, &only), Some(0));
    let other = keys(&["DualSense"]);
    assert_eq!(pick(&example, &other), None);
    assert_eq!(pick(&example, &pads), Some(0));
}

struct FakeWriter {
    written: Arc<Mutex<Vec<Vec<u8>>>>,
    fail: bool,
}

impl OutputWriter for FakeWriter {
    fn write_output(&mut self, data: &[u8]) -> Result<(), InputError> {
        if self.fail {
            return Err(InputError::Backend("hidraw: Broken pipe".into()));
        }
        self.written.lock().unwrap().push(data.to_vec());
        Ok(())
    }
}

fn numbered_pad() -> HidSummary {
    let mut descriptor = vec![0x05, 0x01, 0x09, 0x05, 0xA1, 0x01];
    descriptor.extend([0x85, 0x01, 0x75, 0x08, 0x95, 0x3F, 0x81, 0x02]);
    descriptor.extend([0x06, 0x00, 0xFF, 0x09, 0x02]);
    descriptor.extend([0x85, 0x05, 0x95, 0x1F, 0x91, 0x02]);
    descriptor.push(0xC0);
    coroom_proto::hid::parse(&descriptor).unwrap()
}

fn outputs_with(fail: bool) -> (PadOutputs, Arc<Mutex<Vec<Vec<u8>>>>) {
    let written = Arc::new(Mutex::new(Vec::new()));
    let writer = FakeWriter {
        written: Arc::clone(&written),
        fail,
    };
    (
        PadOutputs::new(Box::new(writer), numbered_pad(), "Sample gamepad", "help"),
        written,
    )
}

#[derive(Default)]
pub(super) struct FakeMotors {
    pub(super) set: Vec<Rumble>,
    pub(super) unsupported: bool,
}

impl Motors for FakeMotors {
    fn set(&mut self, rumble: Rumble) -> Result<(), String> {
        if self.unsupported {
            return Err("it has no rumble".to_owned());
        }
        self.set.push(rumble);
        Ok(())
    }
}
