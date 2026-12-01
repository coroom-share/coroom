use std::time::Duration;

use super::*;

fn key(vendor: u16, product: u16, name: &str) -> PadKey {
    PadKey {
        vendor,
        product,
        name: name.to_owned(),
    }
}

fn hid(id: u64, vendor: u16, product: u16, bus: u16, access: RawAccess) -> HidController {
    HidController {
        id,
        key: key(vendor, product, "Example Wireless Controller"),
        bus,
        from_device: true,
        access,
    }
}

fn states(assessed: &[Assessed]) -> Vec<(PadSource, SeenState)> {
    assessed
        .iter()
        .map(|seen| (seen.pad.source, seen.pad.state))
        .collect()
}

#[test]
fn a_dualsense_the_system_does_not_list_is_read_over_hid() {
    let assessed = assess(&[hid(7, 0x054c, 0x0ce6, 5, RawAccess::Open)], &[]);
    assert_eq!(states(&assessed), [(PadSource::Hid, SeenState::Ready)]);
    assert_eq!(assessed[0].origin, Origin::Direct(7));
    assert_eq!(assessed[0].pad.bus, PadBus::Bluetooth);
    assert!(assessed[0].usable());
}

#[test]
fn the_system_entry_of_a_dualsense_read_over_hid_steps_aside() {
    let listed = [
        (
            key(0x054c, 0x0ce6, "Wireless Controller"),
            PadLooks::Gamepad,
        ),
        (key(0x1234, 0x5678, "Example pad"), PadLooks::Gamepad),
    ];
    let assessed = assess(&[hid(7, 0x054c, 0x0ce6, 3, RawAccess::Open)], &listed);
    assert_eq!(
        states(&assessed),
        [
            (
                PadSource::System,
                SeenState::Rejected(Rejection::ReadOverHid)
            ),
            (PadSource::System, SeenState::Ready),
            (PadSource::Hid, SeenState::Ready),
        ]
    );
    assert!(!assessed[0].usable());
    assert!(assessed[1].usable());
    assert_eq!(assessed[2].pad.bus, PadBus::Usb);
}

#[test]
fn a_dualsense_that_cannot_be_read_says_why_and_the_system_entry_stays() {
    let listed = [(
        key(0x054c, 0x0df2, "Wireless Controller"),
        PadLooks::Gamepad,
    )];
    let refused = assess(&[hid(1, 0x054c, 0x0df2, 3, RawAccess::Refused)], &listed);
    assert_eq!(
        states(&refused),
        [
            (PadSource::System, SeenState::Ready),
            (PadSource::Hid, SeenState::Rejected(Rejection::CannotOpen)),
        ]
    );
    assert!(!refused[1].usable());
    let missing = assess(&[hid(1, 0x054c, 0x0df2, 3, RawAccess::Missing)], &[]);
    assert_eq!(
        missing[0].pad.state,
        SeenState::Rejected(Rejection::NoRawCollection)
    );
    let built_by_another = HidController {
        from_device: false,
        ..hid(1, 0x054c, 0x0ce6, 3, RawAccess::Missing)
    };
    assert_eq!(
        assess(&[built_by_another], &[])[0].pad.state,
        SeenState::Rejected(Rejection::Virtual)
    );
}

#[test]
fn other_hid_controllers_are_reported_only_when_the_system_misses_them() {
    let other = hid(3, 0x1234, 0x5678, 3, RawAccess::Unprobed);
    let listed = [(key(0x1234, 0x5678, "Example pad"), PadLooks::Gamepad)];
    assert_eq!(
        states(&assess(std::slice::from_ref(&other), &listed)),
        [(PadSource::System, SeenState::Ready)]
    );
    assert_eq!(
        states(&assess(&[other], &[])),
        [(PadSource::Hid, SeenState::Rejected(Rejection::NotListed))]
    );
}

#[test]
fn system_devices_that_are_not_gamepads_carry_their_reason() {
    let listed = [
        (key(0x1234, 0x0001, "Example keyboard"), PadLooks::NotAPad),
        (key(0x1234, 0x0002, "Example wheel"), PadLooks::Joystick),
    ];
    let assessed = assess(&[], &listed);
    assert_eq!(
        states(&assessed),
        [
            (PadSource::System, SeenState::Rejected(Rejection::NotAPad)),
            (
                PadSource::System,
                SeenState::Rejected(Rejection::NeedsChoice)
            ),
        ]
    );
    assert!(assessed.iter().all(Assessed::usable));
    assert_eq!(assessed[1].origin, Origin::Listed(1));
}

#[test]
fn every_rejection_explains_itself() {
    for reason in [
        Rejection::NotAPad,
        Rejection::NeedsChoice,
        Rejection::ReadOverHid,
        Rejection::NotListed,
        Rejection::Virtual,
        Rejection::NoRawCollection,
        Rejection::CannotOpen,
    ] {
        assert!(reason.to_string().len() > 20, "{reason:?}");
    }
    assert_eq!(PadBus::from_code(0), PadBus::Unknown);
}

#[test]
fn input_heard_is_noted_at_most_once_per_refresh() {
    let start = Instant::now();
    let refresh = Duration::from_millis(250);
    let mut heard = Vec::new();
    assert!(
        hear(&mut heard, 1, start, refresh),
        "the first input of a device"
    );
    assert!(!hear(
        &mut heard,
        1,
        start + Duration::from_millis(100),
        refresh
    ));
    assert!(hear(
        &mut heard,
        2,
        start + Duration::from_millis(100),
        refresh
    ));
    assert_eq!(heard, [(1, start), (2, start + Duration::from_millis(100))]);
    assert!(hear(&mut heard, 1, start + refresh, refresh));
    assert_eq!(heard[0], (1, start + refresh));
}
