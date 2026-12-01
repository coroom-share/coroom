use coroom_session::input::{GamepadButton, InputEvent, Recorded, RecordingSink};
use coroom_session::{Permissions, Session};

use crate::common::TestServer;
use crate::support::*;

fn button(button: GamepadButton) -> InputEvent {
    InputEvent::GamepadButton {
        slot: 2,
        button,
        pressed: true,
    }
}

#[test]
fn j_a_guest_with_the_video_off_moves_nothing_and_keeps_the_pad() {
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
    guest.input().send(button(GamepadButton::A));
    guest.input().send(key(17, true));
    wait_until("the button and W", LIMIT, || sink.events_of(id).len() == 2);

    guest.set_video_paused(true).expect("turn the video off");
    wait_until("ReleaseAll", LIMIT, || {
        sink.log().contains(&Recorded::ReleaseAll { guest: id })
    });
    assert!(status(&host, id).video_paused);
    let at_pause = sink.len();
    let dropped = status(&host, id).input.dropped;
    guest.input().send(key(30, true));
    guest.input().send(button(GamepadButton::B));
    wait_until("the drops with the video off", LIMIT, || {
        status(&host, id).input.dropped >= dropped + 2
    });
    assert_eq!(
        sink.len(),
        at_pause,
        "nothing more after ReleaseAll: {:?}",
        sink.log()
    );
    assert!(
        !sink.log().contains(&Recorded::GamepadReleased { slot: 2 }),
        "the gamepad stays plugged in: {:?}",
        sink.log()
    );
    assert_eq!(sink.assigned_slots(), vec![2], "in its slot");

    guest.set_video_paused(false).expect("turn the video on");
    wait_until("the host sees it on", LIMIT, || {
        !status(&host, id).video_paused
    });
    guest.input().send(key(31, true));
    wait_until("S after turning it on", LIMIT, || {
        sink.events_of(id).last() == Some(&key(31, true))
    });
    guest.input().send(button(GamepadButton::X));
    wait_until("the gamepad after turning it on", LIMIT, || {
        sink.events_of(id).last() == Some(&button(GamepadButton::X))
    });
    guest.close();
    host.close();
    drop(server);
}
