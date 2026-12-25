use super::*;
use crossbeam_channel::Sender;

pub(super) fn shot(width: u32, height: u32) -> Shot {
    Shot {
        still: still(width, height),
        delay: Duration::from_millis(40),
    }
}

pub(super) fn queue() -> (Sender<Shot>, Frames) {
    let (sender, shots) = bounded(FRAMES_AHEAD);
    let awaited = Arc::new(AtomicBool::new(false));
    (sender, Frames { shots, awaited })
}

fn rolling(app: &mut App, value: u8, spot: Spot) -> Sender<Shot> {
    let (sender, frames) = queue();
    sender.send(shot(1, 1)).expect("first");
    sender.send(shot(2, 1)).expect("second");
    tell(app, PictureMsg::Reel(id(value), spot, Some(frames)));
    sender
}

pub(super) fn width(app: &App, value: u8, spot: Spot) -> Option<u32> {
    let frame = app.chat.pictures.frame(id(value), spot);
    frame.map(|still| still.width)
}

pub(super) fn playing() -> (App, Sender<Shot>) {
    let mut app = chat_open();
    message(&mut app, animated(1));
    state(&mut app, 1, ChatImageState::Ready);
    let asked = tell(&mut app, PictureMsg::InSight([id(1)].into()));
    let side = thumb_side(1200, 800);
    assert!(asked.contains(&PictureJob::Play(id(1), Spot::Chat, side)));
    let sender = rolling(&mut app, 1, Spot::Chat);
    (app, sender)
}

pub(super) fn tick(app: &mut App, millis: u64) {
    app.now += Duration::from_millis(millis);
    app.update(Message::Tick);
}

fn in_ms(app: &App, millis: u64) -> Option<Instant> {
    Some(app.now + Duration::from_millis(millis))
}

#[test]
fn each_frame_waits_for_its_delay() {
    let (mut app, sender) = playing();
    assert_eq!(width(&app, 1, Spot::Chat), Some(1));
    assert_eq!(next_frame(&app), in_ms(&app, 40));
    assert_eq!(app.next_tick(), in_ms(&app, 40), "the window wakes up");
    tick(&mut app, 20);
    assert_eq!(width(&app, 1, Spot::Chat), Some(1));
    tick(&mut app, 20);
    assert_eq!(width(&app, 1, Spot::Chat), Some(2));
    assert_eq!(next_frame(&app), None, "none ready: its thread will say");
    tick(&mut app, 70);
    assert_eq!(width(&app, 1, Spot::Chat), Some(2));
    sender.send(shot(3, 1)).expect("room");
    tell(&mut app, PictureMsg::Rolled);
    assert!(app.next_tick().is_some_and(|at| at <= app.now));
    tick(&mut app, 0);
    assert_eq!(width(&app, 1, Spot::Chat), Some(3));
}

#[test]
fn it_plays_only_while_its_bubble_is_on_screen() {
    let (mut app, sender) = playing();
    tell(&mut app, PictureMsg::InSight([].into()));
    assert_eq!(width(&app, 1, Spot::Chat), None);
    assert_eq!(next_frame(&app), None);
    assert!(sender.send(shot(3, 1)).is_err(), "its thread ends");
}

#[test]
fn it_stops_without_the_focus_and_goes_on_from_there() {
    let (mut app, _sender) = playing();
    for pause in [
        Message::WindowFocused(false),
        Message::WindowOccluded(true),
        Message::Guest(guest::Msg::ForwardingChanged(true)),
    ] {
        let resume = match &pause {
            Message::WindowFocused(_) => Message::WindowFocused(true),
            Message::WindowOccluded(_) => Message::WindowOccluded(false),
            _ => Message::Guest(guest::Msg::ForwardingChanged(false)),
        };
        app.update(pause);
        assert_eq!(next_frame(&app), None);
        app.update(resume);
        assert!(next_frame(&app).is_some());
    }
    app.update(Message::WindowFocused(false));
    tick(&mut app, 400);
    assert_eq!(width(&app, 1, Spot::Chat), Some(1), "still, not gone");
    app.update(Message::WindowFocused(true));
    tick(&mut app, 1);
    assert_eq!(width(&app, 1, Spot::Chat), Some(2));
    let (sender, frames) = queue();
    sender.send(shot(5, 1)).expect("room");
    sender.send(shot(6, 1)).expect("room");
    tell(&mut app, PictureMsg::Reel(id(1), Spot::Chat, Some(frames)));
    tick(&mut app, 500);
    assert_eq!(next_frame(&app), None);
    sender.send(shot(7, 1)).expect("room");
    assert_eq!(next_frame(&app), in_ms(&app, 40), "it does not race");
    app.system.reduced_motion = Some(true);
    assert_eq!(next_frame(&app), None);
}

#[test]
fn the_viewer_plays_it_large_and_the_bubble_rests() {
    let (mut app, _sender) = playing();
    app.system.reduced_motion = Some(true);
    let asked = tell(&mut app, PictureMsg::Open(id(1)));
    assert!(
        asked
            .iter()
            .any(|job| matches!(job, PictureJob::Play(_, Spot::Viewer, 1200))),
        "at its own size"
    );
    let _large = rolling(&mut app, 1, Spot::Viewer);
    tick(&mut app, 40);
    assert_eq!(width(&app, 1, Spot::Viewer), Some(2));
    assert_eq!(width(&app, 1, Spot::Chat), Some(1));
    tell(&mut app, PictureMsg::Close);
    assert_eq!(width(&app, 1, Spot::Viewer), None);
}

#[test]
fn an_animation_that_cannot_play_shows_its_first_frame() {
    let (mut app, sender) = playing();
    drop(sender);
    tick(&mut app, 40);
    assert_eq!(width(&app, 1, Spot::Chat), None);
    let sharp = Some(still(9, 1));
    tell(&mut app, PictureMsg::Decoded(id(1), Spot::Chat, 1, sharp));
    let seen = app.chat.pictures.seen(id(1)).expect("image");
    assert_eq!(seen.face().map(|still| still.width), Some(9));
    assert!(app.update(Message::Tick).is_empty(), "not asked again");
    tell(&mut app, PictureMsg::Open(id(1)));
    let first = tell(&mut app, PictureMsg::Reel(id(1), Spot::Viewer, None));
    assert!(
        matches!(first.as_slice(), [PictureJob::Decode(_, Spot::Viewer, _)]),
        "the viewer shows it large: {first:?}"
    );
}
