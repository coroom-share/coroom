use coroom_input::inject::{Recorded, RecordingSink};
use coroom_transport::proto::control::PadState as HostPad;
use coroom_transport::proto::input::{GamepadTransport, PadData};

use super::{commands, declared, device, pad_only, told, worker};
use crate::remote::SessionWarning;
use crate::remote::input::Job;
use crate::remote::{Command, SessionEvent};
use crate::{GuestId, Permissions};

#[test]
fn a_repeated_declaration_keeps_the_pad_and_is_answered_again() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let mut rx = commands(&worker);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: pad_only(2),
    });
    let declared = PadData::Device {
        slot: 2,
        device: device(GamepadTransport::XInput),
    };
    for _ in 0..3 {
        worker.handle(Job::Declare {
            guest,
            pads: vec![declared.clone()],
        });
    }
    let log = sink.log();
    let connected = log
        .iter()
        .filter(|entry| matches!(entry, Recorded::RawConnected { slot: 2, .. }))
        .count();
    assert_eq!(connected, 1, "{log:?}");
    assert!(
        !log.iter()
            .any(|entry| matches!(entry, Recorded::RawDisconnected { .. })),
        "{log:?}"
    );
    let mut answers = 0;
    while let Ok(command) = rx.try_recv() {
        if matches!(
            command,
            Command::GamepadMode {
                slot: 2,
                raw: false,
                ..
            }
        ) {
            answers += 1;
        }
    }
    assert_eq!(answers, 3);
}

#[test]
fn a_pad_that_cannot_be_created_is_told_to_the_host_and_to_the_guest() {
    let sink = RecordingSink::new();
    sink.break_pads(
        "cannot open /dev/uinput to create the virtual gamepad. Install the udev rule:\n  echo …",
    );
    let mut worker = worker(&sink);
    let mut rx = commands(&worker);
    let events = worker.core.events_rx.clone();
    let (bea, carla) = (GuestId(1), GuestId(2));
    for (guest, slot) in [(bea, 1), (carla, 2)] {
        worker.handle(Job::Permissions {
            guest,
            permissions: pad_only(slot),
        });
    }
    worker.publish(false);
    for guest in [bea, carla] {
        let problem = worker.guests[&guest].pad_problem.clone().expect("reason");
        assert!(
            problem.contains("/dev/uinput") && problem.contains("udev rule"),
            "{problem}"
        );
    }
    let mut warnings = Vec::new();
    while let Ok(event) = events.try_recv() {
        if let SessionEvent::Warning(text) = event {
            warnings.push(text);
        }
    }
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        matches!(warnings[0], SessionWarning::PadNotCreated { slot: 1, .. })
            && matches!(warnings[1], SessionWarning::PadNotCreated { slot: 2, .. }),
        "{warnings:?}"
    );
    let reports = told(&mut rx);
    assert_eq!(reports.len(), 2, "{reports:?}");
    for (report, slot) in reports.iter().zip([1, 2]) {
        assert_eq!(report.0, slot);
        assert_eq!(
            report.1,
            HostPad::Failed("cannot open /dev/uinput to create the virtual gamepad".to_owned())
        );
    }
    worker.handle(Job::Declare {
        guest: bea,
        pads: vec![declared(1, true)],
    });
    assert!(sink.raw_slots().is_empty());
    assert_eq!(
        worker.guests[&bea].pad.as_ref().and_then(|pad| pad.note),
        None
    );
    sink.fix_pads();
    worker.handle(Job::Declare {
        guest: bea,
        pads: vec![declared(1, false)],
    });
    worker.publish(false);
    assert_eq!(worker.guests[&bea].pad_problem, None);
    assert_eq!(sink.assigned_slots(), vec![1]);
    assert_eq!(told(&mut rx).last(), Some(&(1, HostPad::Ready, None)));
    worker.handle(Job::Permissions {
        guest: carla,
        permissions: Permissions::VIEW_ONLY,
    });
    assert!(events.try_recv().is_err());
}
