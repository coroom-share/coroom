use super::reels::{playing, queue, shot, tick, width};
use super::*;

fn upload(jobs: Vec<PictureJob>) -> Large {
    match <[PictureJob; 1]>::try_from(jobs) {
        Ok([PictureJob::Upload(large)]) => large,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_big_frame_is_shown_once_it_is_in_the_graphics_memory() {
    let (mut app, _sender) = playing();
    tell(&mut app, PictureMsg::Open(id(1)));
    let (sender, frames) = queue();
    sender.send(shot(1000, 600)).expect("room");
    sender.send(shot(1001, 600)).expect("room");
    let rolled = PictureMsg::Reel(id(1), Spot::Viewer, Some(frames));
    let first = upload(tell(&mut app, rolled));
    assert_eq!(width(&app, 1, Spot::Viewer), None, "it would blink");
    assert_eq!(next_frame(&app), None, "nothing to do until it is there");
    tell(&mut app, PictureMsg::Uploaded(id(1), Some(first)));
    assert_eq!(next_frame(&app), Some(app.now));
    let second = upload(jobs(app.update(Message::Tick)));
    assert_eq!(width(&app, 1, Spot::Viewer), Some(1000));
    tick(&mut app, 40);
    assert_eq!(width(&app, 1, Spot::Viewer), Some(1000), "not there yet");
    tell(&mut app, PictureMsg::Uploaded(id(1), Some(second.clone())));
    tick(&mut app, 1);
    assert_eq!(width(&app, 1, Spot::Viewer), Some(1001));
    tell(&mut app, PictureMsg::Uploaded(id(1), Some(second)));
    assert!(
        app.chat.pictures.large(id(1)).is_none(),
        "a late one is dropped"
    );
}

#[test]
fn an_animation_the_renderer_refuses_shows_its_first_frame() {
    let (mut app, _sender) = playing();
    tell(&mut app, PictureMsg::Open(id(1)));
    let (sender, frames) = queue();
    sender.send(shot(1000, 600)).expect("room");
    let rolled = PictureMsg::Reel(id(1), Spot::Viewer, Some(frames));
    tell(&mut app, rolled);
    let first = tell(&mut app, PictureMsg::Uploaded(id(1), None));
    assert!(matches!(
        first.as_slice(),
        [PictureJob::Decode(_, Spot::Viewer, _)]
    ));
    assert_eq!(next_frame(&app), None);
}
