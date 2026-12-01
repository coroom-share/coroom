use super::*;
use crate::ui::app::tests::{account, app};
use coroom_transport::proto::api::{Friend, Friends};

fn picture() -> AvatarImage {
    AvatarImage::from_rgba_levels(vec![(32, vec![200; 32 * 32 * 4])]).expect("avatar")
}

fn friend(id: u64, avatar: Option<u64>) -> Friend {
    Friend {
        id,
        username: format!("friend{id}"),
        display_name: format!("Friend {id}"),
        online: true,
        activity: Default::default(),
        avatar,
    }
}

#[test]
fn each_version_is_asked_for_once() {
    let mut store = Store::default();
    assert_eq!(
        store.missing([(1, 10), (2, 20), (0, 30)]),
        vec![(1, 10), (2, 20)]
    );
    assert!(
        store.missing([(1, 10), (3, 20)]).is_empty(),
        "already requested"
    );
    store.loaded(10, Ok(picture()));
    store.loaded(20, Err(Unavailable::Unusable));
    assert!(store.get(Some(10)).is_some());
    assert!(store.get(Some(20)).is_none());
    assert!(
        store.missing([(1, 10), (2, 20)]).is_empty(),
        "neither what arrived nor what cannot be read"
    );
    assert_eq!(
        store.missing([(1, 11)]),
        vec![(1, 11)],
        "a new version does"
    );
    store.retry_unreachable();
    assert!(
        store.missing([(2, 20)]).is_empty(),
        "what cannot be read is never requested again"
    );
}

#[test]
fn what_did_not_arrive_over_the_network_is_asked_for_again_once_per_retry() {
    let mut store = Store::default();
    assert_eq!(store.missing([(1, 10)]), vec![(1, 10)]);
    store.loaded(10, Err(Unavailable::Unreachable));
    for _ in 0..3 {
        assert!(
            store.missing([(1, 10)]).is_empty(),
            "not until there is a server"
        );
    }
    store.retry_unreachable();
    assert_eq!(store.missing([(1, 10)]), vec![(1, 10)]);
    assert!(store.missing([(1, 10)]).is_empty(), "already requested");
    store.loaded(10, Ok(picture()));
    assert!(store.get(Some(10)).is_some());
}

fn fetches(effects: &[Effect]) -> Vec<(u64, u64)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::FetchAvatars(list) => Some(list.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn an_avatar_lost_to_the_network_comes_back_with_the_server() {
    let mut app = app();
    let mut me = account();
    me.avatar = Some(7);
    let user = me.user_id;
    app.account = Some(me);
    let online = |app: &mut App, online: bool| {
        app.update(Message::Event(Event::ServerStatus {
            rtt_ms: online.then_some(12.0),
            online,
        }))
    };
    assert_eq!(fetches(&online(&mut app, true)), vec![(user, 7)]);
    let effects = app.update(Message::Event(Event::AvatarLoaded {
        version: 7,
        image: Err(Unavailable::Unreachable),
    }));
    assert!(
        fetches(&effects).is_empty(),
        "the failure does not request it again"
    );
    for _ in 0..3 {
        assert!(
            fetches(&online(&mut app, true)).is_empty(),
            "still answering: not a new notice"
        );
    }
    assert!(fetches(&online(&mut app, false)).is_empty());
    assert_eq!(
        fetches(&online(&mut app, true)),
        vec![(user, 7)],
        "the server is back"
    );
    app.update(Message::Event(Event::AvatarLoaded {
        version: 7,
        image: Err(Unavailable::Unreachable),
    }));
    let friends = Event::Friends(Ok(Friends {
        friends: vec![friend(2, None)],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    }));
    assert_eq!(
        fetches(&app.update(Message::Event(friends))),
        vec![(user, 7)]
    );
    app.update(Message::Event(Event::AvatarLoaded {
        version: 7,
        image: Err(Unavailable::Unusable),
    }));
    online(&mut app, false);
    assert!(fetches(&online(&mut app, true)).is_empty());
}

#[test]
fn the_own_avatar_is_fetched_again_after_the_upload_reports_back() {
    let mut app = app();
    app.account = Some(account());
    let user = app.account.as_ref().expect("account").user_id;
    app.update(Message::Event(Event::AvatarPicked(Ok(Some(
        PathBuf::from("/tmp/photo.png"),
    )))));
    app.update(Message::Event(Event::AvatarLoaded {
        version: 5,
        image: Err(Unavailable::Unreachable),
    }));
    let effects = app.update(Message::Event(Event::AvatarChanged(Ok(Some(5)))));
    assert_eq!(fetches(&effects), vec![(user, 5)]);
}

#[test]
fn events_bring_the_versions_that_are_missing() {
    let mut app = app();
    let mut me = account();
    me.avatar = Some(7);
    let user = me.user_id;
    app.account = Some(me);
    let effects = app.update(Message::Event(Event::Friends(Ok(Friends {
        friends: vec![friend(2, Some(8)), friend(3, None)],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    }))));
    assert_eq!(fetches(&effects), vec![(user, 7), (2, 8)]);

    let effects = app.update(Message::Event(Event::Avatar {
        user: 3,
        avatar: Some(9),
    }));
    assert!(
        effects.contains(&Effect::FetchAvatars(vec![(3, 9)])),
        "{effects:?}"
    );
    app.update(Message::Event(Event::AvatarLoaded {
        version: 9,
        image: Ok(picture()),
    }));
    let friends = app.friends.loaded().expect("friends");
    assert_eq!(friends.friends[1].avatar, Some(9));
    assert!(app.avatars.get(Some(9)).is_some());
}

mod more;
