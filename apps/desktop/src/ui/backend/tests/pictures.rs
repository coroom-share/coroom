use coroom_session::codec::picture::{Format, Picture, Preview};

use super::*;
use crate::ui::backend::pictures::{done, pasted};
use crate::ui::screens::chat::{
    ChatImageId, ChatImageState, Offered, Parcel, PictureJob, PictureMsg, Spot,
};

fn answer(job: PictureJob) -> PictureMsg {
    let (notify, answers) = recorder();
    runs::backend(notify).picture(job);
    match answers.recv_timeout(Duration::from_secs(10)) {
        Ok(Message::Chat(crate::ui::screens::chat::Msg::Picture(msg))) => msg,
        other => panic!("{other:?}"),
    }
}

#[test]
fn without_a_room_what_needs_the_image_says_it_is_gone() {
    let id = ChatImageId([7; 16]);
    for job in [
        PictureJob::Decode(id, Spot::Chat, 100),
        PictureJob::Play(id, Spot::Viewer, 100),
        PictureJob::Save(id, "coroom.png".to_owned()),
    ] {
        let said = answer(job);
        assert!(
            matches!(said, PictureMsg::Missing(at, ChatImageState::Gone) if at == id),
            "{said:?}"
        );
    }
}

#[test]
fn without_a_room_nothing_is_sent_and_it_says_so() {
    let picture = Picture {
        format: Format::Png,
        width: 1,
        height: 1,
        bytes: vec![0],
        preview: Preview {
            width: 1,
            height: 1,
            rgb: vec![0; 3],
        },
    };
    let said = answer(PictureJob::Send(vec![Parcel {
        ticket: 5,
        picture: Arc::new(picture),
        text: String::new(),
    }]));
    assert!(matches!(said, PictureMsg::Posted(5, Err(_))), "{said:?}");
}

#[test]
fn what_the_clipboard_and_the_dialog_say() {
    let image = || vec![Offered::Encoded(vec![1])];
    assert!(matches!(pasted(7, Some(image())), PictureMsg::Pasted(7, found) if found == image()));
    let nothing = |found| match pasted(7, found) {
        PictureMsg::NothingToPaste { ticket: 7, late } => late,
        other => panic!("{other:?}"),
    };
    assert!(!nothing(Some(Vec::new())), "no image: the text is pasted");
    assert!(nothing(None), "it took too long");
    assert!(done(Some(Ok(Some("coroom.png".into())))));
    assert!(done(Some(Ok(None))), "cancelled is not a failure");
    assert!(!done(Some(Err("disk full".to_owned()))) && !done(None));
}
