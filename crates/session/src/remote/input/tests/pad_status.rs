use coroom_input::inject::RecordingSink;
use coroom_transport::proto::control::PadState as HostPad;
use coroom_transport::proto::input::{GamepadTransport, PadData, PadNote};

use super::{commands, declared, device, pad_only, told, worker};
use crate::remote::input::Job;
use crate::remote::input::pad::{RAW_FAILURES, guest_reason};
use crate::remote::{Command, GuestPad};
use crate::{GuestId, Permissions};

#[test]
fn the_guest_is_told_how_its_pad_is_only_when_it_changes() {
    let sink = RecordingSink::new().without_raw();
    let mut worker = worker(&sink);
    let mut rx = commands(&worker);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: pad_only(3),
    });
    worker.publish(false);
    worker.publish(true);
    assert_eq!(told(&mut rx), vec![(3, HostPad::Ready, None)]);
    worker.handle(Job::Declare {
        guest,
        pads: vec![declared(3, true)],
    });
    worker.publish(false);
    let reports = told(&mut rx);
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(reports[0].1, HostPad::Ready);
    assert_eq!(
        reports[0].2.as_deref(),
        Some(PadNote::HostCouldNotCreate.wire()),
        "the sink's own text stays in the log"
    );
    worker.handle(Job::Paused(true));
    worker.publish(false);
    worker.handle(Job::Paused(false));
    worker.publish(false);
    let states: Vec<HostPad> = told(&mut rx)
        .into_iter()
        .map(|(_, state, _)| state)
        .collect();
    assert_eq!(states, vec![HostPad::Paused, HostPad::Ready]);
    worker.handle(Job::Permissions {
        guest,
        permissions: Permissions::VIEW_ONLY,
    });
    worker.publish(false);
    assert!(told(&mut rx).is_empty());
}

#[test]
fn a_raw_pad_that_stops_taking_reports_falls_back_to_converted() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let mut rx = commands(&worker);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: pad_only(1),
    });
    worker.handle(Job::Declare {
        guest,
        pads: vec![declared(1, true)],
    });
    assert_eq!(sink.raw_slots(), vec![1]);
    let report = || Job::Declare {
        guest,
        pads: vec![PadData::Report {
            slot: 1,
            data: vec![0; 8],
        }],
    };
    worker.handle(report());
    sink.break_raw_reports();
    for _ in 0..RAW_FAILURES - 1 {
        worker.handle(report());
    }
    assert_eq!(sink.raw_slots(), vec![1], "still passthrough");
    worker.handle(report());
    assert!(sink.raw_slots().is_empty(), "converted again");
    let pad = worker.guests[&guest].pad.as_ref().expect("gamepad");
    assert!(!pad.active);
    assert_eq!(pad.note, Some(PadNote::PassthroughStopped));
    let mut modes = Vec::new();
    while let Ok(command) = rx.try_recv() {
        if let Command::GamepadMode { raw, .. } = command {
            modes.push(raw);
        }
    }
    assert_eq!(modes, vec![true, false]);
}

#[test]
fn what_a_guest_declares_is_shown_as_one_clean_line() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: pad_only(1),
    });
    let mut device = device(GamepadTransport::Converted {
        reason: "no\tpermission\u{0}".to_owned(),
    });
    let mut known = device.clone();
    known.transport = GamepadTransport::Converted {
        reason: format!("{}.", PadNote::NoPermission.wire()),
    };
    device.name = "Example\n\u{202e}gamepad".to_owned();
    worker.handle(Job::Declare {
        guest,
        pads: vec![PadData::Device { slot: 1, device }],
    });
    let status: GuestPad = worker.guests[&guest]
        .pad
        .as_ref()
        .expect("gamepad")
        .status();
    assert_eq!(status.name, "Example gamepad");
    worker.handle(Job::Declare {
        guest,
        pads: vec![PadData::Device {
            slot: 1,
            device: known,
        }],
    });
    let pad = worker.guests[&guest].pad.as_ref().expect("gamepad");
    assert_eq!(pad.status().note, Some(PadNote::NoPermission));
    assert_eq!(
        status.note,
        Some(PadNote::Unknown),
        "free text is not shown"
    );
    assert_eq!(guest_reason("cannot. Install the rule:\n  echo"), "cannot");
    assert_eq!(
        guest_reason("driver not installed: install it"),
        "driver not installed: install it"
    );
}
