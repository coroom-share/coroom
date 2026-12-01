use coroom_desktop::ui::app::{Event, Message, Page};
use coroom_desktop::ui::screens::host;
use coroom_desktop::ui::shots::{NARROW, SIZE, ShotRenderer, WIDE};
use coroom_ui::widget as ui;
use iced_core::{Rectangle, Size};

use crate::support::{measure, room_scene};

#[test]
fn join_requests_and_the_mic_do_not_move_the_rail_or_the_page() {
    let mut shots = match ShotRenderer::new() {
        Ok(shots) => shots,
        Err(err) => {
            eprintln!("no rail test: {err}");
            return;
        }
    };
    for (width, height) in [WIDE, SIZE, NARROW] {
        let mut app = room_scene();
        app.window = Size::new(width as f32, height as f32);
        assert_eq!(
            ui::rail_is_wide(app.window.width),
            width == WIDE.0,
            "{width}: rail width"
        );
        for page in [Page::Host, Page::Home, Page::Friends] {
            app.update(Message::Navigate(page));
            app.page_change = None;
            let before = measure(shots.renderer(), &app);
            app.update(Message::Event(Event::JoinRequested {
                from_user: 4,
                from_name: "Dani".to_owned(),
            }));
            assert_eq!(app.host.join_requests.len(), 1, "the request arrived");
            let requested = measure(shots.renderer(), &app);
            assert_eq!(before, requested, "{width} {page:?}: with the request");
            let muted = app.host.room.as_ref().expect("room").voice.mic_muted;
            app.update(Message::Host(host::Msg::SelfMute(!muted)));
            assert_ne!(
                app.host.room.as_ref().expect("room").voice.mic_muted,
                muted,
                "the microphone changed"
            );
            let toggled = measure(shots.renderer(), &app);
            assert_eq!(before, toggled, "{width} {page:?}: with the microphone");
            app.host.join_requests.clear();
            app.update(Message::Host(host::Msg::SelfMute(muted)));
            app.toasts.clear();
        }
    }
}

#[test]
fn changing_destination_keeps_the_rail_and_the_room() {
    let mut shots = match ShotRenderer::new() {
        Ok(shots) => shots,
        Err(err) => {
            eprintln!("no rail test: {err}");
            return;
        }
    };
    let mut app = room_scene();
    let mut first: Option<Vec<(&'static str, Rectangle)>> = None;
    for page in [
        Page::Home,
        Page::Friends,
        Page::Settings,
        Page::Account,
        Page::Host,
    ] {
        app.update(Message::Navigate(page));
        app.page_change = None;
        assert!(app.host.is_open(), "{page:?}: the room is still open");
        let now = measure(shots.renderer(), &app);
        match &first {
            None => first = Some(now),
            Some(first) => assert_eq!(first, &now, "{page:?}: the rail does not move"),
        }
    }
}
