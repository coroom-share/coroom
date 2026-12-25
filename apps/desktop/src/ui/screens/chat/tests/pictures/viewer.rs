use super::*;

fn sides(jobs: Vec<PictureJob>) -> Vec<u32> {
    jobs.into_iter()
        .filter_map(|job| match job {
            PictureJob::Decode(_, Spot::Viewer, side) => Some(side),
            _ => None,
        })
        .collect()
}

fn open_at(app: &mut App, n: u8) -> Option<u32> {
    sides(tell(app, PictureMsg::Open(id(n)))).pop()
}

#[test]
fn previous_and_next_go_round_and_skip_what_is_gone() {
    let mut app = conversation(4);
    state(&mut app, 2, ChatImageState::Gone);
    tell(&mut app, PictureMsg::Open(id(1)));
    let mut step = |forward: bool| {
        tell(&mut app, PictureMsg::Step { forward });
        viewed(&app)
    };
    assert_eq!(step(true), Some(id(3)));
    assert_eq!(step(true), Some(id(4)));
    assert_eq!(step(true), Some(id(1)));
    assert_eq!(step(false), Some(id(4)));
    state(&mut app, 4, ChatImageState::Gone);
    tell(&mut app, PictureMsg::Step { forward: false });
    assert_eq!(viewed(&app), Some(id(3)), "it goes on from a lost one");
    let mut alone = conversation(1);
    tell(&mut alone, PictureMsg::Open(id(1)));
    tell(&mut alone, PictureMsg::Step { forward: true });
    assert_eq!(viewed(&alone), Some(id(1)));
}

#[test]
fn the_large_image_is_asked_at_the_size_it_is_shown() {
    let mut app = conversation(1);
    app.window = Size::new(500.0, 500.0);
    let side = viewer_side(1200, 800, viewer_stage(app.window), 1.0);
    assert_eq!(open_at(&mut app, 1), Some(side));
    let decoded = PictureMsg::Decoded(id(1), Spot::Viewer, side, Some(still(3, 2)));
    assert!(sides(tell(&mut app, decoded)).is_empty());
    let shown = |app: &App| Some(app.chat.pictures.large(id(1))?.still.width);
    assert_eq!(shown(&app), Some(3));
    app.scale = 2.0;
    let asked = sides(jobs(app.update(Message::Tick)));
    assert_eq!(asked, [side * 2], "sharper on a denser screen");
    assert_eq!(shown(&app), Some(3), "the one it had stays meanwhile");
}

#[test]
fn a_big_image_is_shown_once_it_is_in_the_graphics_memory() {
    let mut app = conversation(1);
    let side = open_at(&mut app, 1).expect("asked");
    let big = still(1024, 600);
    let decoded = PictureMsg::Decoded(id(1), Spot::Viewer, side, Some(big.clone()));
    let asked = tell(&mut app, decoded);
    let large = Large {
        id: id(1),
        side,
        still: big,
    };
    assert_eq!(asked, [PictureJob::Upload(large.clone())]);
    tell(&mut app, PictureMsg::Uploaded(id(1), None));
    assert!(app.chat.pictures.large(id(1)).is_none());
    let failed = |app: &App| {
        app.chat
            .pictures
            .viewer
            .as_ref()
            .map(|viewer| viewer.failed)
    };
    assert_eq!(failed(&app), Some(true), "it says so");
    tell(&mut app, PictureMsg::Uploaded(id(1), Some(large)));
    assert!(app.chat.pictures.large(id(1)).is_some());
}

#[test]
fn the_last_large_images_are_kept_until_the_viewer_closes() {
    let count = u8::try_from(LARGES_KEPT).expect("small") + 1;
    let mut app = conversation(count);
    for n in 1..=count {
        let side = open_at(&mut app, n).expect("asked");
        let decoded = PictureMsg::Decoded(id(n), Spot::Viewer, side, Some(still(1, 1)));
        tell(&mut app, decoded);
    }
    let kept = |app: &App, n: u8| app.chat.pictures.large(id(n)).is_some();
    assert!(!kept(&app, 1) && kept(&app, 2) && kept(&app, count));
    let back = tell(&mut app, PictureMsg::Step { forward: false });
    assert!(back.is_empty(), "nothing to decode going back");
    tell(&mut app, PictureMsg::Close);
    assert!(!kept(&app, count), "nothing is held once closed");
}

#[test]
fn saving_names_the_file_by_its_time_and_says_only_failures() {
    let mut app = conversation(1);
    tell(&mut app, PictureMsg::Open(id(1)));
    let asked = tell(&mut app, PictureMsg::Save);
    let name = "coroom-20261015-210200.png".to_owned();
    assert_eq!(asked, [PictureJob::Save(id(1), name)]);
    assert!(tell(&mut app, PictureMsg::Save).is_empty(), "one dialog");
    app.toasts.clear();
    tell(&mut app, PictureMsg::Saved(true));
    assert!(app.toasts.is_empty());
    assert_eq!(tell(&mut app, PictureMsg::Save).len(), 1);
    tell(&mut app, PictureMsg::Saved(false));
    assert_eq!(app.toasts[0].text, t!("chat-image-error-save"));
    let mut twins = conversation(3);
    tell(&mut twins, PictureMsg::Open(id(3)));
    let asked = tell(&mut twins, PictureMsg::Save);
    let name = "coroom-20261015-210200-3.png".to_owned();
    assert_eq!(asked, [PictureJob::Save(id(3), name)], "sent together");
    let names = [ChatImageFormat::Jpeg, ChatImageFormat::Gif];
    assert_eq!(names.map(extension), ["jpg", "gif"]);
}

#[test]
fn opening_a_picture_not_downloaded_yet_fetches_it() {
    let mut app = chat_open();
    message(&mut app, with_picture(1, false));
    let asked = tell(&mut app, PictureMsg::Open(id(1)));
    assert!(asked.contains(&PictureJob::Fetch(id(1))));
    assert!(tell(&mut app, PictureMsg::Save).is_empty());
}

#[test]
fn a_picture_missing_while_it_is_open_is_fetched_once() {
    let mut app = conversation(1);
    tell(&mut app, PictureMsg::Open(id(1)));
    assert_eq!(tell(&mut app, PictureMsg::Save).len(), 1);
    let missing = PictureMsg::Missing(id(1), ChatImageState::Waiting);
    let asked = tell(&mut app, missing);
    assert_eq!(asked, [PictureJob::Fetch(id(1))]);
    assert!(jobs(app.update(Message::Tick)).is_empty());
    assert!(tell(&mut app, PictureMsg::Save).is_empty(), "not here yet");
    let asked = sides(state(&mut app, 1, ChatImageState::Ready));
    assert_eq!(asked.len(), 1);
    assert_eq!(tell(&mut app, PictureMsg::Save).len(), 1);
}

#[test]
fn an_image_that_cannot_be_decoded_large_says_so() {
    let mut app = conversation(1);
    let side = open_at(&mut app, 1).expect("asked");
    let nothing = PictureMsg::Decoded(id(1), Spot::Viewer, side, None);
    assert!(tell(&mut app, nothing).is_empty(), "not asked again");
    let viewer = app.chat.pictures.viewer.as_ref().expect("open");
    assert!(viewer.failed);
}
