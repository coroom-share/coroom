use coroom_session::remote::{ChatImageFailure, ChatImageState};

use super::*;
use crate::events::{ImageProgress, OutgoingImage, UiEvent};
use crate::sentence::Sentence;

const NOW: u64 = 1_700_000_000_000;

fn shown(outbox: &Outbox) -> Vec<OutgoingImage> {
    match outbox.event() {
        UiEvent::ChatOutbox { images } => images,
        other => panic!("not an outbox: {other:?}"),
    }
}

fn states(outbox: &Outbox) -> Vec<&'static str> {
    shown(outbox)
        .iter()
        .map(|image| image.image.progress.state)
        .collect()
}

fn with_tray(count: usize) -> Outbox {
    let mut outbox = Outbox::default();
    for key in 1..=count {
        outbox
            .add(key as u64, picture(Format::Png))
            .expect("room in the tray");
    }
    outbox
}

#[test]
fn the_tray_holds_four_and_each_goes_as_its_own_message_with_the_text_first() {
    let mut outbox = with_tray(TRAY_MAX);
    let full = outbox.add(9, picture(Format::Png)).expect_err("full");
    assert_eq!(full.sentence, Sentence::new("image_tray_full"));
    assert_eq!(states(&outbox), ["tray"; 4]);

    let mut next = 0;
    let mut texts = Vec::new();
    outbox.send("over the pass", NOW, |_, text| {
        next += 1;
        texts.push(text.to_owned());
        Ok(id(next))
    });
    assert_eq!(texts, ["over the pass", "", "", ""]);
    assert_eq!(states(&outbox), ["sending"; 4]);
    assert_eq!(outbox.tray(), 0, "the tray is free again");
    let first = &shown(&outbox)[0];
    assert_eq!(first.text, "over the pass");
    assert_eq!(first.at_unix_ms, NOW);
    assert_eq!(first.image.id, "01".repeat(16));
}

#[test]
fn images_go_in_the_order_they_were_picked_whichever_is_ready_first() {
    let mut outbox = Outbox::default();
    for key in [7, 5, 6] {
        outbox
            .add(key, picture(Format::Png))
            .expect("room in the tray");
    }
    assert_eq!(outbox.remove(8), None);
    outbox
        .add(8, picture(Format::Png))
        .expect("removed while it was prepared");
    let keys: Vec<_> = shown(&outbox).iter().map(|image| image.key).collect();
    assert_eq!(keys, [5, 6, 7]);
}

#[test]
fn an_image_that_fails_keeps_its_text_until_it_is_sent_again_or_removed() {
    let mut outbox = with_tray(2);
    outbox.send("hello", NOW, |_, text| match text {
        "" => Ok(id(2)),
        _ => Err(Failure::new(
            Sentence::new("chat_error_too_fast").with(3),
            "too fast",
        )),
    });
    let [first, second] = &shown(&outbox)[..] else {
        panic!("two images");
    };
    assert_eq!(first.image.progress, ImageProgress::at("failed"));
    assert_eq!(
        first.error,
        Some(Sentence::new("chat_error_too_fast").with(3))
    );
    assert_eq!(first.image.id, first.key.to_string(), "never on the wire");
    assert_eq!(second.error, None);

    assert!(outbox.failed(id(2), ChatImageState::Failed(ChatImageFailure::Send)));
    assert_eq!(states(&outbox), ["failed", "failed"]);
    assert_eq!(
        shown(&outbox)[1].error,
        Some(Sentence::new("image_not_sent"))
    );

    let key = first.key;
    outbox.retry(key, NOW + 1, |_, text| {
        assert_eq!(text, "hello");
        Ok(id(3))
    });
    assert_eq!(states(&outbox), ["sending", "failed"]);
    outbox.retry(key, NOW + 2, |_, _| panic!("it is already on its way"));

    let cancelled = outbox.remove(key).expect("there");
    assert_eq!(cancelled.uploading, Some(id(3)), "the upload is cancelled");
    let failed = outbox.remove(second.key).expect("there");
    assert_eq!(failed.uploading, None, "nothing left to cancel");
    assert_eq!(outbox.remove(second.key), None);
    assert!(shown(&outbox).is_empty());
}

#[test]
fn the_message_takes_the_place_of_the_image_on_its_way() {
    let mut outbox = with_tray(2);
    let mut next = 0;
    outbox.send("", NOW, |_, _| {
        next += 1;
        Ok(id(next))
    });
    let progress = ChatImageState::Sending { sent: 5, total: 9 };
    assert!(
        !outbox.failed(id(1), progress),
        "progress does not resend the queue"
    );
    let whole = Some(Taken { uploading: None });
    assert_eq!(outbox.arrived(id(1)), whole);
    assert_eq!(outbox.arrived(id(1)), None, "only once");
    assert_eq!(outbox.arrived(id(9)), None, "someone else's");
    assert_eq!(shown(&outbox).len(), 1);

    let late = ChatImageState::Failed(ChatImageFailure::Send);
    assert!(outbox.failed(id(2), late));
    assert_eq!(outbox.arrived(id(2)), whole, "the echo came after all");
    assert!(shown(&outbox).is_empty());
}

#[test]
fn a_message_that_arrives_after_a_retry_still_clears_the_queue() {
    let late = ChatImageState::Failed(ChatImageFailure::Send);
    let mut outbox = with_tray(1);
    let key = shown(&outbox)[0].key;
    outbox.send("", NOW, |_, _| Ok(id(1)));
    assert!(outbox.failed(id(1), late));
    outbox.retry(key, NOW, |_, _| {
        Err(Failure::new(Sentence::new("chat_error_no_host"), "no host"))
    });
    assert_eq!(states(&outbox), ["failed"]);
    outbox.retry(key, NOW, |_, _| Ok(id(2)));
    assert!(!outbox.failed(id(1), late), "that attempt is over");
    let taken = outbox.arrived(id(1)).expect("the first attempt was posted");
    assert_eq!(taken.uploading, Some(id(2)), "the second is not needed");
    assert!(shown(&outbox).is_empty());
}

#[test]
fn an_image_is_found_by_the_id_the_interface_shows() {
    let mut outbox = with_tray(1);
    let key = shown(&outbox)[0].image.id.clone();
    assert!(outbox.picture(&key).is_some());
    outbox.send("", NOW, |_, _| Ok(id(0xab)));
    assert!(outbox.picture(&key).is_none());
    assert!(outbox.picture(&"ab".repeat(16)).is_some());
}
