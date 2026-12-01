use coroom_desktop::remote::play_script;
use coroom_session::input::script::Step;
use coroom_session::input::{GamepadButton, InputEvent, Recorded, RecordingSink};
use coroom_session::{Permissions, Session, SessionError, SessionState};

use crate::common::TestServer;
use crate::support::*;

#[test]
fn d_pause_releases_everything_and_drops_until_resumed() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut guest = guest(&server, &code);
    let id = connected(&host, &guest, 0);
    allow(&mut host, &guest, id, kbm());

    guest.input().send(key(17, true));
    wait_until("W pressed", LIMIT, || {
        sink.events_of(id) == vec![key(17, true)]
    });
    host.set_paused(true).expect("pause");
    assert_eq!(host.state(), SessionState::Paused);
    wait_until("ReleaseAll", LIMIT, || {
        sink.log().contains(&Recorded::ReleaseAll { guest: id })
    });
    let at_pause = sink.len();
    play_script(
        &guest.input(),
        &script(vec![
            Step::Event(key(30, true)),
            Step::MouseMoves {
                count: 50,
                hz: 1000.0,
                dx: 2,
                dy: 0,
                numbered: false,
            },
            Step::Event(key(30, false)),
        ]),
    )
    .expect("script while paused");
    wait_until("the drops of the pause", LIMIT, || {
        status(&host, id).input.dropped >= 52
    });
    assert_eq!(
        sink.len(),
        at_pause,
        "nothing more after ReleaseAll: {:?}",
        sink.log()
    );

    host.set_paused(false).expect("resume");
    guest.input().send(key(31, true));
    wait_until("S after resuming", LIMIT, || {
        sink.events_of(id).last() == Some(&key(31, true))
    });
    assert_eq!(sink.len(), at_pause + 1);
    guest.close();
    host.close();
    drop(server);
}

#[test]
fn e_kicking_releases_everything_and_frees_the_slot() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut guest = guest(&server, &code);
    let id = connected(&host, &guest, 0);
    allow(
        &mut host,
        &guest,
        id,
        Permissions {
            keyboard_mouse: true,
            gamepad_slot: Some(2),
            voice: false,
            gamepad_raw: true,
        },
    );
    guest.input().send(InputEvent::GamepadButton {
        slot: 2,
        button: GamepadButton::Start,
        pressed: true,
    });
    guest.input().send(key(57, true));
    wait_until("both pressed", LIMIT, || sink.events_of(id).len() == 2);
    assert_eq!(sink.assigned_slots(), vec![2]);

    host.kick(id).expect("kick");
    wait_until("ReleaseAll and the slot free", LIMIT, || {
        let log = sink.log();
        log.contains(&Recorded::ReleaseAll { guest: id })
            && log.contains(&Recorded::GamepadReleased { slot: 2 })
    });
    assert!(sink.assigned_slots().is_empty());
    assert!(guest.wait(LIMIT), "the guest ends");
    assert_eq!(guest.end_reason(), Some(SessionError::Removed));
    wait_until("the leave", LIMIT, || host.guests().is_empty());

    let mut other = start_guest(server.config(), &code);
    let other_id = connected(&host, &other, 0);
    allow(
        &mut host,
        &other,
        other_id,
        Permissions {
            gamepad_slot: Some(2),
            ..Permissions::VIEW_ONLY
        },
    );
    wait_until("slot 2 of the new one", LIMIT, || {
        sink.assigned_slots() == vec![2]
    });
    other.close();
    guest.close();
    host.close();
    drop(server);
}
