use super::*;

#[test]
fn a_picture_is_blurred_first_and_decoded_when_ready() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    let seen = app.chat.pictures.seen(id(1)).expect("image");
    assert!(matches!(seen.state, ChatImageState::Waiting) && seen.expected);
    let asked = tell(&mut app, PictureMsg::InSight([id(1)].into()));
    assert!(matches!(asked.as_slice(), [PictureJob::Blur(at, _)] if *at == id(1)));
    assert!(
        tell(&mut app, PictureMsg::InSight([id(1)].into())).is_empty(),
        "once"
    );
    tell(&mut app, PictureMsg::Blurred(id(1), still(2, 2)));
    let asked = state(&mut app, 1, ChatImageState::Ready);
    let side = thumb_side(1200, 800);
    assert_eq!(asked, [PictureJob::Decode(id(1), Spot::Chat, side)]);
    let sharp = Some(still(3, 3));
    tell(
        &mut app,
        PictureMsg::Decoded(id(1), Spot::Chat, side, sharp),
    );
    let seen = app.chat.pictures.seen(id(1)).expect("image");
    assert_eq!(seen.face().map(|still| still.width), Some(3));
    assert!(seen.blur.here().is_none(), "the preview is not kept");
}

#[test]
fn a_picture_that_cannot_be_decoded_stays_blurred_and_out_of_the_viewer() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    message(&mut app, with_picture(2, false));
    state(&mut app, 2, ChatImageState::Ready);
    tell(&mut app, PictureMsg::InSight([id(1)].into()));
    tell(&mut app, PictureMsg::Blurred(id(1), still(2, 2)));
    state(&mut app, 1, ChatImageState::Ready);
    let nothing = PictureMsg::Decoded(id(1), Spot::Chat, 1, None);
    assert!(tell(&mut app, nothing).is_empty(), "not asked again");
    let seen = app.chat.pictures.seen(id(1)).expect("image");
    assert_eq!(seen.face().map(|still| still.width), Some(2));
    assert_eq!(seen.trouble(), Some(Trouble::Broken));
    assert_eq!(viewable(&app), [id(2)]);
}

#[test]
fn the_newest_eight_of_the_history_come_alone_and_the_rest_on_click() {
    let mut app = chat_open();
    let messages: Vec<ChatLine> = (1..=10).map(|n| with_picture(n, false)).collect();
    let history = SessionEvent::ChatHistory { messages };
    app.update(Message::Event(Event::Guest(history)));
    let expected = |app: &App, n: u8| app.chat.pictures.seen(id(n)).expect("image").expected;
    assert!(!expected(&app, 2) && expected(&app, 3) && expected(&app, 10));
    let fetched = tell(&mut app, PictureMsg::Fetch(id(1)));
    assert_eq!(fetched, [PictureJob::Fetch(id(1))]);
    assert!(expected(&app, 1), "now it shows progress");
    let (received, total) = (1, 4);
    state(&mut app, 1, ChatImageState::Fetching { received, total });
    assert!(tell(&mut app, PictureMsg::Fetch(id(1))).is_empty());
    let failed = ChatImageState::Failed(ChatImageFailure::Fetch);
    state(&mut app, 1, failed);
    assert_eq!(tell(&mut app, PictureMsg::Fetch(id(1))).len(), 1);
    let messages = vec![with_picture(10, false)];
    let history = SessionEvent::ChatHistory { messages };
    app.update(Message::Event(Event::Guest(history)));
    assert!(
        app.chat.pictures.seen(id(3)).is_none(),
        "gone from the chat"
    );
}

#[test]
fn clearing_the_chat_drops_every_image_but_the_ones_on_their_way() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    state(&mut app, 1, ChatImageState::Ready);
    attached(&mut app, 1);
    app.update(Message::Chat(Msg::Send));
    tell(&mut app, PictureMsg::Open(id(1)));
    assert!(app.chat.pictures.viewer.is_some());
    app.update(Message::Event(Event::Guest(SessionEvent::ChatCleared)));
    assert!(app.chat.pictures.viewer.is_none());
    assert!(app.chat.pictures.seen(id(1)).is_none());
    assert_eq!(
        app.chat.pictures.outgoing.len(),
        1,
        "it is still on its way"
    );
}

#[test]
fn with_the_chat_closed_the_notice_brings_the_thumbnail() {
    let mut app = guest_app();
    app.update(Message::WindowFocused(false));
    let effects = message(&mut app, with_picture(1, false));
    let body = t!("chat-image-name").to_owned();
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ChatNotify { body: said, .. } if *said == body))
    );
    assert!(matches!(jobs(effects).as_slice(), [PictureJob::Blur(..)]));
    let asked = state(&mut app, 1, ChatImageState::Ready);
    assert!(matches!(
        asked.as_slice(),
        [PictureJob::Decode(_, Spot::Chat, _)]
    ));
    assert!(bubbles(&app).is_some());
}

#[test]
fn a_picture_dropped_from_the_store_is_downloaded_again_on_demand() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    state(&mut app, 1, ChatImageState::Ready);
    let expected = |app: &App| app.chat.pictures.seen(id(1)).expect("image").expected;
    state(&mut app, 1, ChatImageState::Waiting);
    assert!(!expected(&app), "nothing is on its way");
    let asked = tell(&mut app, PictureMsg::Fetch(id(1)));
    assert_eq!(asked, [PictureJob::Fetch(id(1))]);
    assert!(expected(&app));
    state(&mut app, 1, ChatImageState::Ready);
    tell(&mut app, PictureMsg::InSight([id(1)].into()));
    let missing = PictureMsg::Missing(id(1), ChatImageState::Waiting);
    assert!(tell(&mut app, missing).is_empty());
    let seen = app.chat.pictures.seen(id(1)).expect("image");
    assert!(seen.trouble().is_none() && !seen.expected);
    assert!(matches!(seen.state, ChatImageState::Waiting));
    let side = thumb_side(1200, 800);
    let asked = state(&mut app, 1, ChatImageState::Ready);
    assert_eq!(asked, [PictureJob::Decode(id(1), Spot::Chat, side)]);
}

#[test]
fn what_the_host_no_longer_has_is_gone_and_not_asked_again() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    state(&mut app, 1, ChatImageState::Ready);
    tell(&mut app, PictureMsg::Open(id(1)));
    let missing = PictureMsg::Missing(id(1), ChatImageState::Gone);
    assert!(tell(&mut app, missing).is_empty());
    let seen = app.chat.pictures.seen(id(1)).expect("image");
    assert!(matches!(seen.state, ChatImageState::Gone));
    assert!(jobs(app.update(Message::Tick)).is_empty());
}

#[test]
fn a_picture_that_is_not_the_announced_one_cannot_be_asked_again() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    let failed = |reason| ChatImageState::Failed(reason);
    state(&mut app, 1, failed(ChatImageFailure::Invalid));
    assert!(tell(&mut app, PictureMsg::Fetch(id(1))).is_empty());
    assert!(viewable(&app).is_empty());
    state(&mut app, 1, failed(ChatImageFailure::Fetch));
    let asked = tell(&mut app, PictureMsg::Fetch(id(1)));
    assert_eq!(asked, [PictureJob::Fetch(id(1))]);
    let known = PictureMsg::Known(id(1), ChatImageState::Ready);
    tell(&mut app, known);
    assert!(app.chat.pictures.is_ready(id(1)), "it was already here");
}
