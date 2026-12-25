use coroom_desktop::ui::app::{App, Event, Message};
use coroom_desktop::ui::screens::chat;
use coroom_desktop::ui::shots::{SIZE, scenes};
use coroom_render::wgpu::{GpuContext, create_instance};
use coroom_session::remote::{ChatAuthor, ChatLine, SessionEvent};
use iced_core::{Event as UiEvent, Font, Pixels, Point, Size, mouse, renderer, window};
use iced_runtime::user_interface::{Cache, UserInterface};
use iced_wgpu::graphics::Shell;
use iced_wgpu::{Engine, Renderer, wgpu};

const SIZES: [(f32, f32); 4] = [
    (SIZE.0 as f32, SIZE.1 as f32),
    (640.0, 480.0),
    (380.0, 900.0),
    (3840.0, 2160.0),
];

fn renderer() -> Option<Renderer> {
    let gpu = match GpuContext::new(&create_instance(None), None) {
        Ok(gpu) => gpu,
        Err(err) => {
            eprintln!("no graphics adapter, skipped: {err}");
            return None;
        }
    };
    let engine = Engine::new(
        &gpu.adapter,
        gpu.device.clone(),
        gpu.queue.clone(),
        wgpu::TextureFormat::Rgba8Unorm,
        None,
        Shell::headless(),
    );
    Some(Renderer::new(engine, Font::DEFAULT, Pixels(14.0)))
}

fn frame(app: &mut App, renderer: &mut Renderer, size: (f32, f32), cache: Cache) -> Cache {
    app.window = Size::new(size.0, size.1);
    let theme = app.theme;
    let mut interface =
        UserInterface::build(app.view(), Size::new(size.0, size.1), cache, renderer);
    let position = Point::new(size.0 * 0.8, size.1 * 0.5);
    let cursor = mouse::Cursor::Available(position);
    let mut messages = Vec::new();
    let mut clipboard = iced_core::clipboard::Null;
    let _ = interface.update(
        &[
            UiEvent::Mouse(mouse::Event::CursorMoved { position }),
            UiEvent::Window(window::Event::RedrawRequested(app.now)),
        ],
        cursor,
        renderer,
        &mut clipboard,
        &mut messages,
    );
    interface.draw(
        renderer,
        &theme,
        &renderer::Style {
            text_color: theme.text_color(),
        },
        cursor,
    );
    let cache = interface.into_cache();
    for message in messages {
        let _ = app.update(message);
    }
    cache
}

fn say(app: &mut App, seq: u64, text: &str) {
    let _ = app.update(Message::Event(Event::Host(SessionEvent::ChatMessage(
        ChatLine {
            author: ChatAuthor {
                guest: 0,
                leaf: 0,
                name: String::new(),
            },
            text: text.to_owned(),
            at_unix_ms: 1_000 + seq,
            own: true,
            image: None,
        },
    ))));
}

#[test]
fn every_scene_survives_resizing_with_the_cache() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    for scene in scenes() {
        let mut app = scene.app;
        let mut cache = Cache::new();
        for size in SIZES.iter().chain(SIZES.iter().rev()) {
            cache = frame(&mut app, &mut renderer, *size, cache);
        }
    }
}

#[test]
fn clearing_the_room_chat_keeps_the_tree() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut rooms = 0;
    for scene in scenes() {
        let mut app = scene.app;
        if !app.host.is_open() {
            continue;
        }
        rooms += 1;
        let size = SIZES[0];
        for (seq, text) in ["hello", "can you hear me?", "https://coroom.example.com"]
            .into_iter()
            .enumerate()
        {
            say(&mut app, seq as u64, text);
        }
        let mut cache = frame(&mut app, &mut renderer, size, Cache::new());
        cache = frame(&mut app, &mut renderer, size, cache);
        let _ = app.update(Message::Chat(chat::Msg::AskClear));
        assert!(
            app.chat.confirm_clear,
            "{}: asks for confirmation",
            scene.name
        );
        cache = frame(&mut app, &mut renderer, size, cache);
        let _ = app.update(Message::Chat(chat::Msg::ConfirmClear));
        cache = frame(&mut app, &mut renderer, size, cache);
        let _ = app.update(Message::Event(Event::Host(SessionEvent::ChatCleared)));
        cache = frame(&mut app, &mut renderer, size, cache);
        say(&mut app, 10, "otra vez");
        cache = frame(&mut app, &mut renderer, size, cache);
        let _ = frame(&mut app, &mut renderer, SIZES[1], cache);
    }
    assert!(rooms > 0, "no scene with the room open");
}

#[test]
fn the_chat_field_keeps_the_focus_when_the_tray_empties() {
    use iced_core::widget::{Id, operation::focusable};
    let Some(mut renderer) = renderer() else {
        return;
    };
    let scene = coroom_desktop::ui::shots::scene("14-chat-image-tray-light");
    let mut app = scene.expect("scene with a tray").app;
    let size = Size::new(SIZE.0 as f32, SIZE.1 as f32);
    let mut interface = UserInterface::build(app.view(), size, Cache::new(), &mut renderer);
    let mut field = focusable::focus::<()>(Id::new(chat::INPUT_ID));
    interface.operate(&renderer, &mut field);
    let focus = coroom_desktop::ui::focus::focus(&mut interface, &renderer);
    assert!(focus.focused.is_some(), "the field takes the focus");
    let cache = interface.into_cache();
    assert!(!app.chat.pictures.tray.is_empty());
    app.update(Message::Chat(chat::Msg::Send));
    assert!(app.chat.pictures.tray.is_empty());
    let mut interface = UserInterface::build(app.view(), size, cache, &mut renderer);
    let after = coroom_desktop::ui::focus::focus(&mut interface, &renderer);
    assert_eq!(after, focus, "writing goes on after sending");
}
