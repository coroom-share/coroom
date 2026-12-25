use iced_core::{Event as UiEvent, mouse, window};
use iced_runtime::user_interface::{Cache, UserInterface};

use super::*;
use crate::ui::shots::{ScrollPage, ShotRenderer, scene};

fn renderer() -> Option<ShotRenderer> {
    ShotRenderer::new()
        .map_err(|err| eprintln!("no graphics adapter: {err}"))
        .ok()
}

fn shown(app: &mut App, shots: &mut ShotRenderer, cache: &mut Cache) -> BTreeSet<ChatImageId> {
    let renderer = shots.renderer();
    let mut interface =
        UserInterface::build(app.view(), app.window, std::mem::take(cache), renderer);
    let _ = interface.update(
        &[UiEvent::Window(window::Event::RedrawRequested(app.now))],
        mouse::Cursor::Unavailable,
        renderer,
        &mut iced_core::clipboard::Null,
        &mut Vec::new(),
    );
    let changed = in_sight(app, |sight| interface.operate(renderer, sight));
    *cache = interface.into_cache();
    if let Some(message) = changed {
        app.update(message);
    }
    app.chat.pictures.shown.clone()
}

fn scroll(
    app: &App,
    shots: &mut ShotRenderer,
    cache: &mut Cache,
    operation: &mut impl iced_core::widget::Operation,
) {
    let renderer = shots.renderer();
    let mut interface =
        UserInterface::build(app.view(), app.window, std::mem::take(cache), renderer);
    interface.operate(renderer, operation);
    *cache = interface.into_cache();
}

#[test]
fn sending_goes_back_to_the_end_of_the_list() {
    let Some(mut shots) = renderer() else {
        return;
    };
    let mut app = scene("14-chat-light").expect("chat").app;
    app.chat.pictures = Pictures::default();
    app.chat.entries.clear();
    let mut cache = Cache::new();
    message(&mut app, animated(1));
    for _ in 0..12 {
        message(&mut app, line(2, "Carla", "hello", false));
    }
    message(&mut app, with_picture(2, false));
    assert_eq!(shown(&mut app, &mut shots, &mut cache), [id(2)].into());
    let mut up = ScrollPage(9_999.0, false);
    scroll(&app, &mut shots, &mut cache, &mut up);
    assert_eq!(shown(&mut app, &mut shots, &mut cache), [id(1)].into());
    scroll(&app, &mut shots, &mut cache, &mut to_the_end());
    assert_eq!(shown(&mut app, &mut shots, &mut cache), [id(2)].into());
}

#[test]
fn only_what_the_list_shows_counts_as_seen() {
    let Some(mut shots) = renderer() else {
        return;
    };
    let mut app = scene("14-chat-light").expect("chat").app;
    app.chat.pictures = Pictures::default();
    app.chat.entries.clear();
    let mut cache = Cache::new();
    message(&mut app, animated(1));
    assert_eq!(shown(&mut app, &mut shots, &mut cache), [id(1)].into());
    for n in 0..12 {
        message(&mut app, line(2, "Carla", "hello", false));
        shown(&mut app, &mut shots, &mut cache);
        assert!(n > 0 || app.chat.pictures.shown.contains(&id(1)));
    }
    let seen = shown(&mut app, &mut shots, &mut cache);
    assert!(seen.is_empty(), "new messages pushed it out: {seen:?}");
    message(&mut app, with_picture(2, false));
    assert_eq!(shown(&mut app, &mut shots, &mut cache), [id(2)].into());
    app.window.height = 300.0;
    let tall = ChatPicture {
        height: 60_000,
        ..picture(3, ChatImageFormat::Png)
    };
    let tall = ChatLine {
        image: Some(tall),
        ..with_picture(3, false)
    };
    message(&mut app, tall);
    message(&mut app, line(2, "Carla", "under it", false));
    assert_eq!(shown(&mut app, &mut shots, &mut cache), [id(3)].into());
    app.update(Message::Chat(Msg::Close));
    app.now += Duration::from_secs(1);
    app.update(Message::Tick);
    assert!(shown(&mut app, &mut shots, &mut cache).is_empty(), "closed");
}
