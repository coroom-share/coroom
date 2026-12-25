use super::*;

fn full() -> (App, u8) {
    let mut app = chat_open();
    let count = u8::try_from(SEEN_STILLS).expect("small");
    for n in 0..count {
        message(&mut app, with_picture(n, false));
        state(&mut app, n, ChatImageState::Ready);
        tell(&mut app, PictureMsg::InSight([id(n)].into()));
        decoded(&mut app, n);
    }
    tell(&mut app, PictureMsg::InSight([].into()));
    (app, count)
}

fn decoded(app: &mut App, n: u8) -> Vec<PictureJob> {
    let sharp = Some(still(1, 1));
    tell(app, PictureMsg::Decoded(id(n), Spot::Chat, 1, sharp))
}

fn kept(app: &App, n: u8) -> bool {
    let seen = app.chat.pictures.seen(id(n)).expect("image");
    seen.still.here().is_some()
}

#[test]
fn only_so_many_decoded_pictures_are_kept() {
    let (mut app, count) = full();
    message(&mut app, with_picture(count, false));
    state(&mut app, count, ChatImageState::Ready);
    tell(&mut app, PictureMsg::InSight([id(count)].into()));
    decoded(&mut app, count);
    assert_eq!((0..=count).filter(|n| kept(&app, *n)).count(), SEEN_STILLS);
    assert!(!kept(&app, 0) && kept(&app, count), "the oldest seen goes");
    let asked = tell(&mut app, PictureMsg::InSight([id(0)].into()));
    assert!(
        asked
            .iter()
            .any(|job| matches!(job, PictureJob::Decode(at, ..) if *at == id(0))),
        "it comes back when it is seen again"
    );
    app.update(Message::Chat(Msg::Close));
    let own = count + 1;
    message(&mut app, with_picture(own, true));
    app.chat.pictures.develop(id(own), Some(still(1, 1)));
    assert_eq!((0..=own).filter(|n| kept(&app, *n)).count(), SEEN_STILLS);
}

#[test]
fn what_was_seen_again_stays_longer() {
    let (mut app, count) = full();
    tell(&mut app, PictureMsg::InSight([id(0)].into()));
    message(&mut app, with_picture(count, false));
    state(&mut app, count, ChatImageState::Ready);
    tell(&mut app, PictureMsg::InSight([id(count)].into()));
    decoded(&mut app, count);
    assert!(kept(&app, 0) && !kept(&app, 1));
}

#[test]
fn the_newest_notice_always_brings_its_thumbnail() {
    let mut app = guest_app();
    for n in 1..=4 {
        let asked = jobs(message(&mut app, with_picture(n, false)));
        let own = |job: &PictureJob| matches!(job, PictureJob::Blur(at, _) if *at == id(n));
        assert!(asked.len() == 1 && asked.iter().all(own), "{n}: {asked:?}");
    }
}

#[test]
fn a_notice_keeps_its_thumbnail_however_many_were_seen() {
    let (mut app, count) = full();
    app.update(Message::Chat(Msg::Close));
    message(&mut app, with_picture(count, false));
    let asked = state(&mut app, count, ChatImageState::Ready);
    assert!(matches!(asked.as_slice(), [PictureJob::Decode(..)]));
    assert!(decoded(&mut app, count).is_empty(), "asked once");
    assert!(kept(&app, count));
    assert!(jobs(app.update(Message::Tick)).is_empty());
}

#[test]
fn a_message_that_is_dropped_takes_its_picture_with_it() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    state(&mut app, 1, ChatImageState::Ready);
    tell(&mut app, PictureMsg::Open(id(1)));
    for _ in 0..ENTRIES_MAX {
        message(&mut app, line(2, "Carla", "hello", false));
    }
    assert!(app.chat.pictures.seen(id(1)).is_none());
    assert!(app.chat.pictures.viewer.is_none(), "nothing stays on top");
}
