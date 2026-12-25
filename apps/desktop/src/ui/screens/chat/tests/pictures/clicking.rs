use super::*;

fn seen(state: ChatImageState) -> Seen {
    Seen::new(picture(1, ChatImageFormat::Png), state, true)
}

#[test]
fn a_click_opens_what_is_here_and_downloads_what_waits() {
    let (received, total) = (1, 2);
    let sending = ChatImageState::Sending { sent: 1, total };
    let fetching = ChatImageState::Fetching { received, total };
    let failed = ChatImageState::Failed;
    let says = |state| {
        let seen = seen(state);
        (seen.on_click(), seen.trouble())
    };
    let ready = says(ChatImageState::Ready);
    assert!(matches!(ready, (Some(PictureMsg::Open(_)), None)));
    let queued = says(ChatImageState::Waiting);
    assert!(matches!(queued, (Some(PictureMsg::Fetch(_)), None)));
    for state in [sending, fetching] {
        assert!(matches!(says(state), (None, None)), "{state:?}");
    }
    for (state, trouble) in [
        (ChatImageState::Gone, Trouble::Gone),
        (failed(ChatImageFailure::Fetch), Trouble::NotLoaded),
        (failed(ChatImageFailure::Invalid), Trouble::Broken),
    ] {
        let (click, said) = says(state);
        assert!(click.is_none() && said == Some(trouble), "{state:?}");
    }
}

#[test]
fn a_thumbnail_already_decoded_opens_although_the_image_left_the_store() {
    let mut kept = seen(ChatImageState::Waiting);
    kept.still = Asked::Here(still(1, 1));
    assert!(matches!(kept.on_click(), Some(PictureMsg::Open(_))));
    let mut broken = seen(ChatImageState::Ready);
    broken.still = Asked::Failed;
    assert_eq!(broken.trouble(), Some(Trouble::Broken));
    assert!(broken.on_click().is_none());
}

#[test]
fn a_queued_image_comes_first_when_it_is_clicked() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    assert!(app.chat.pictures.seen(id(1)).expect("image").expected);
    let asked = tell(&mut app, PictureMsg::Fetch(id(1)));
    assert_eq!(asked, [PictureJob::Fetch(id(1))]);
}
