use coroom_desktop::ui::app::{App, Message, Page, Screen};
use coroom_desktop::ui::shots::{NARROW, SIZE, ShotRenderer, WIDE};
use iced_core::{Rectangle, Size};

use crate::support::{measure_items, scene};

type Step = fn(&mut App);

const STATES: &[(&str, &str, Step)] = &[
    ("no room", "05-home-light", |_| {}),
    ("sharing", "09-room-open-light", |_| {}),
    ("sharing on Home", "09-room-open-light", |app| {
        app.update(Message::Navigate(Page::Home));
    }),
    ("room not sharing", "09-room-not-sharing-light", |_| {}),
    ("guest connecting", "11-connecting-light", |_| {}),
    ("guest with video", "13-video-light", |_| {}),
    ("guest on Home", "13-video-light", |app| {
        app.update(Message::Navigate(Page::Home));
    }),
    ("guest on Friends", "13-video-light", |app| {
        app.update(Message::Navigate(Page::Friends));
    }),
    ("guest on Settings", "13-video-light", |app| {
        app.update(Message::Navigate(Page::Settings));
    }),
    ("guest back", "13-video-light", |app| {
        app.update(Message::Navigate(Page::Home));
        app.update(Message::Navigate(Page::Host));
    }),
];

#[test]
fn icons_and_labels_stay_put_while_sharing_and_navigating() {
    let mut shots = match ShotRenderer::new() {
        Ok(shots) => shots,
        Err(err) => {
            eprintln!("no rail test: {err}");
            return;
        }
    };
    for (width, height) in [WIDE, SIZE, NARROW] {
        let mut first: Option<(&str, Vec<(String, Rectangle)>)> = None;
        for (state, name, step) in STATES {
            let mut app = scene(name);
            app.window = Size::new(width as f32, height as f32);
            step(&mut app);
            app.page_change = None;
            app.toasts.clear();
            if state.starts_with("guest") {
                let away = state.ends_with("Home")
                    || state.ends_with("Friends")
                    || state.ends_with("Settings");
                let expected = if away { Screen::Main } else { Screen::Guest };
                assert_eq!(app.screen, expected, "{width} {state}: screen");
            }
            let now = measure_items(shots.renderer(), &app);
            match &first {
                None => first = Some((state, now)),
                Some((reference, first)) => {
                    for ((what, was), (_, is)) in first.iter().zip(&now) {
                        assert_eq!(
                            was, is,
                            "{width}: {what:?} moves between {reference:?} and {state:?}"
                        );
                    }
                }
            }
        }
    }
}
