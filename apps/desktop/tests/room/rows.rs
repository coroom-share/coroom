use coroom_desktop::ui::app::{App, Event, Message};
use coroom_desktop::ui::screens::host;
use coroom_desktop::ui::shots::ShotRenderer;
use coroom_session::remote::{GuestPad, PadTransport};

use crate::support::{guests, measure, open, send};

pub fn data_does_not_move_the_rows(shots: &mut ShotRenderer, app: &mut App, case: &str) {
    let opened = open(app);
    let before = measure(shots.renderer(), app);
    let list = guests(app);

    let ids: Vec<u32> = std::iter::once(0)
        .chain(list.iter().map(|status| status.guest.0))
        .collect();
    send(app, list.clone(), ids);
    assert_eq!(
        before,
        measure(shots.renderer(), app),
        "{case}: everyone talks"
    );
    send(app, list.clone(), Vec::new());
    assert_eq!(
        before,
        measure(shots.renderer(), app),
        "{case}: nobody talks"
    );

    let mut changed = list.clone();
    for (index, status) in changed.iter_mut().enumerate() {
        status.rtt_ms = if index == 0 { None } else { Some(312.7) };
        status.permissions.keyboard_mouse = !status.permissions.keyboard_mouse;
        status.permissions.voice = !status.permissions.voice;
        status.input_key = false;
        status.gamepad = Some(GuestPad {
            name: "Example controller with an extremely long factory name".to_owned(),
            vendor: 0x1234,
            product: 0x5678,
            transport: PadTransport::XInput,
            raw: false,
            note: Some(coroom_session::input::gamepad::PadNote::NeedsKeyboardMouse),
        });
    }
    send(app, changed, vec![1]);
    assert_eq!(before, measure(shots.renderer(), app), "{case}: new data");
    assert_eq!(
        opened,
        open(app),
        "{case}: what arrives opens and closes nothing"
    );

    for (user, name) in [(4, "Dani"), (5, "Eli")] {
        app.update(Message::Event(Event::JoinRequested {
            from_user: user,
            from_name: name.to_owned(),
        }));
    }
    assert_eq!(
        app.host.join_requests.len(),
        2,
        "{case}: the requests arrived"
    );
    let requested = measure(shots.renderer(), app);
    let pushed = requested[0].1.y - before[0].1.y;
    assert!(pushed > 0.0, "{case}: the tray goes before the people");
    for ((person, was), (_, now)) in before.iter().zip(&requested) {
        assert_eq!(
            (was.x, was.width, was.height),
            (now.x, now.width, now.height),
            "{case}: {person:?} keeps its size with requests"
        );
        assert!(
            (now.y - was.y - pushed).abs() < 0.01,
            "{case}: {person:?} moves down as much as the others ({} and {pushed})",
            now.y - was.y
        );
    }
    app.update(Message::Host(host::Msg::DeclineJoin(4)));
    app.update(Message::Host(host::Msg::DeclineJoin(5)));
    assert!(app.host.join_requests.is_empty(), "{case}: answered");
    assert_eq!(
        before,
        measure(shots.renderer(), app),
        "{case}: no requests"
    );
    assert_eq!(opened, open(app), "{case}: still as open as before");

    send(app, list, vec![1]);
    app.toasts.clear();
}
