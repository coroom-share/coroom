use coroom_session::remote::RoomMember;
use coroom_session::{GuestId, Permissions};
use coroom_transport::crypto::SafetyNumber;
use coroom_transport::proto::api::{Friend, FriendRequest, Friends};

use super::*;
use crate::ui::app::tests::app;
use crate::ui::app::{Invitation, Message};
use crate::ui::screens::guest;
use crate::ui::settings::SoundChoice;
use crate::ui::video::VideoFeed;

fn sounds(effects: &[Effect]) -> Vec<SoundEvent> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Sound(event) => Some(*event),
            _ => None,
        })
        .collect()
}

fn event(app: &mut App, event: Event) -> Vec<SoundEvent> {
    sounds(&app.update(Message::Event(event)))
}

fn later(app: &mut App) {
    app.now += COALESCE;
}

fn hosting() -> App {
    let mut app = app();
    app.update(Message::Host(host::Msg::Start));
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "K7Q2MZ".into(),
        fingerprint: "cd".repeat(32),
    })));
    assert!(app.host.room.is_some());
    app
}

fn guest_joined(guest: u32, name: &str) -> Event {
    Event::Host(SessionEvent::GuestJoined {
        guest: GuestId(guest),
        user: u64::from(guest) + 10,
        name: name.into(),
        fingerprint: "ab".repeat(32),
        safety_number: SafetyNumber::between(&[1; 32], &[2; 32]),
        permissions: Permissions::VIEW_ONLY,
    })
}

fn watching() -> App {
    let mut app = app();
    guest::start(&mut app, "K7Q2MZ".into());
    app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    app
}

fn members(names: &[(u32, &str)]) -> Event {
    let names: Vec<_> = names
        .iter()
        .map(|(guest, name)| (*guest, u64::from(*guest) + 10, *name))
        .collect();
    members_of(&names)
}

fn members_of(names: &[(u32, u64, &str)]) -> Event {
    Event::Guest(SessionEvent::Members(
        names
            .iter()
            .map(|(guest, user, name)| RoomMember {
                guest: *guest,
                leaf: *guest,
                name: (*name).into(),
                user: *user,
                avatar: None,
                you: *name == "Ana",
            })
            .collect(),
    ))
}

fn guest_left(guest: u32) -> Event {
    Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(guest),
        kicked: false,
    })
}

fn friends(incoming: &[(u64, &str)]) -> Event {
    let person = |id: u64, name: &str| Friend {
        id,
        username: name.to_lowercase(),
        display_name: name.into(),
        online: false,
        activity: Default::default(),
        avatar: None,
    };
    Event::Friends(Ok(Friends {
        friends: Vec::new(),
        incoming: incoming
            .iter()
            .map(|(id, name)| FriendRequest {
                id: id + 100,
                user: person(*id, name),
                created_at: 0,
            })
            .collect(),
        outgoing: Vec::new(),
    }))
}

#[test]
fn the_host_hears_who_joins_and_leaves_but_not_its_own_kicks() {
    let mut app = hosting();
    assert_eq!(
        event(&mut app, guest_joined(1, "Bea")),
        [SoundEvent::MemberJoined]
    );
    later(&mut app);
    assert_eq!(
        event(
            &mut app,
            Event::Host(SessionEvent::GuestLeft {
                guest: GuestId(1),
                kicked: false,
            })
        ),
        [SoundEvent::MemberLeft]
    );
    later(&mut app);
    event(&mut app, guest_joined(2, "Carla"));
    later(&mut app);
    assert!(
        event(
            &mut app,
            Event::Host(SessionEvent::GuestLeft {
                guest: GuestId(2),
                kicked: true,
            })
        )
        .is_empty(),
        "the kick was done by oneself"
    );
}

mod more;

mod extra;
mod rest;
