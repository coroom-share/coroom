use coroom_audio::{DeviceInfo, DeviceKind};
use coroom_input::gamepad::{ConnectedPad, PadChoice, PadKey, PadKind, PadLooks};

use super::run::{audio_failure, controller_failure};
use super::*;

fn pad(name: &str) -> ConnectedPad {
    ConnectedPad {
        key: PadKey {
            vendor: 0x1234,
            product: 0x5678,
            name: name.to_owned(),
        },
        looks: PadLooks::Gamepad,
        kind: PadKind::Hid,
        active: false,
    }
}

fn device(name: &str, kind: DeviceKind) -> DeviceInfo {
    DeviceInfo {
        name: name.to_owned(),
        description: name.to_owned(),
        kind,
        default: false,
    }
}

#[test]
fn checks_belong_to_one_side_in_page_order() {
    assert!(Check::HOST.iter().all(|check| check.side() == Side::Host));
    assert!(Check::GUEST.iter().all(|check| check.side() == Side::Guest));
    assert_eq!(
        Check::of(Side::Host).len() + Check::of(Side::Guest).len(),
        9
    );
}

#[test]
fn readiness_finds_the_first_failure_of_each_side() {
    let mut readiness = Readiness::checking(&Check::HOST);
    assert!(!readiness.all_ready(Side::Host));
    assert_eq!(readiness.first_failed(Side::Host), None);
    for check in Check::HOST {
        readiness.set(check, CheckState::Ready);
    }
    assert!(readiness.all_ready(Side::Host));
    readiness.set(
        Check::VirtualControllers,
        CheckState::Failed(Failure::NoVirtualControllers),
    );
    readiness.set(
        Check::ScreenCapture,
        CheckState::Failed(Failure::NoScreenCapture),
    );
    assert_eq!(
        readiness.first_failed(Side::Host),
        Some(Check::ScreenCapture)
    );
    assert_eq!(readiness.first_failed(Side::Guest), None);
}

#[test]
fn only_failures_with_a_coroom_action_offer_one() {
    assert_eq!(Failure::RemoteControlNotAllowed.fix(), Some(Fix::Allow));
    assert_eq!(Failure::RemoteControlRefused.fix(), None);
    assert_eq!(Failure::NoVirtualControllers.fix(), None);
    let headphones = Failure::AudioDeviceMissing {
        output: true,
        name: "headphones".into(),
    };
    assert_eq!(headphones.fix(), Some(Fix::ChooseDevice));
    assert_eq!(Failure::NoController.fix(), Some(Fix::ChooseController));
}

#[test]
fn the_chosen_controller_must_be_connected() {
    let sample = pad("Sample controller");
    assert_eq!(
        controller_failure(&[], &PadChoice::Auto),
        Some(Failure::NoController)
    );
    assert_eq!(
        controller_failure(std::slice::from_ref(&sample), &PadChoice::Auto),
        None
    );
    let chosen = PadChoice::Pad(sample.key.clone());
    assert_eq!(
        controller_failure(std::slice::from_ref(&sample), &chosen),
        None
    );
    assert_eq!(
        controller_failure(&[pad("Other")], &chosen),
        Some(Failure::ChosenControllerMissing {
            name: "Sample controller".into()
        })
    );
}

#[test]
fn a_chosen_audio_device_that_is_gone_fails_and_the_default_never_does() {
    let devices = [
        device("speakers", DeviceKind::Sink),
        device("mic", DeviceKind::Source),
    ];
    let mut input = ReadinessInput::default();
    assert_eq!(audio_failure(&devices, &input), None);
    assert_eq!(audio_failure(&[], &input), None, "system default");
    input.output = Some("headphones".into());
    assert_eq!(
        audio_failure(&devices, &input),
        Some(Failure::AudioDeviceMissing {
            output: true,
            name: "headphones".into()
        })
    );
    input.output = Some("speakers".into());
    input.microphone = Some("speakers".into());
    assert_eq!(
        audio_failure(&devices, &input),
        Some(Failure::AudioDeviceMissing {
            output: false,
            name: "speakers".into()
        }),
        "a sink is not a microphone"
    );
}

#[test]
fn every_check_runs_without_a_room() {
    let readiness = run(&Check::HOST, &ReadinessInput::default());
    assert_eq!(readiness.states.len(), Check::HOST.len());
    assert!(
        readiness
            .states
            .iter()
            .all(|(_, state)| *state != CheckState::Checking)
    );
}

#[test]
fn remote_control_needs_a_saved_permission_only_where_the_system_asks_each_time() {
    use super::run::remote_control_failure;
    assert_eq!(
        remote_control_failure(true, false),
        Some(Failure::RemoteControlNotAllowed)
    );
    assert_eq!(remote_control_failure(true, true), None);
    assert_eq!(remote_control_failure(false, false), None);
}
