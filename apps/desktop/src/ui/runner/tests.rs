use iced_core::widget::operation::focusable;
use iced_core::widget::{Id, Operation};
use iced_core::{Point, Rectangle};
use iced_widget::text_editor;

use super::*;
use crate::ui::shots::{ShotRenderer, scene};

struct Field(Option<Rectangle>);

impl Operation for Field {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, _: Option<&Id>, bounds: Rectangle, _: &mut dyn focusable::Focusable) {
        self.0 = Some(bounds);
    }
}

#[test]
fn a_click_reaches_the_button_although_the_chat_field_loses_the_focus() {
    let Ok(mut shots) = ShotRenderer::new() else {
        return;
    };
    let mut app = scene("14-chat-light")
        .expect("scene with the chat open")
        .app;
    app.chat.composing = true;
    app.chat.draft = text_editor::Content::with_text("hello");
    let window = app.window;
    let renderer = shots.renderer();
    let mut interface =
        UserInterface::build(app.view(), window, user_interface::Cache::new(), renderer);
    let mut field = Field(None);
    interface.operate(renderer, &mut field);
    interface.operate(
        renderer,
        &mut focusable::focus::<()>(Id::new(chat::INPUT_ID)),
    );
    let mut cache = interface.into_cache();
    let field = field.0.expect("chat field");
    let half = coroom_ui::tokens::size::CONTROL / 2.0;
    let send = Point::new(
        field.x + field.width + coroom_ui::tokens::space::XS + half,
        field.y + field.height - half,
    );
    let mut said = Vec::new();
    for event in [
        mouse::Event::CursorMoved { position: send },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        let pressing = matches!(event, mouse::Event::ButtonPressed(_));
        let mut interface = UserInterface::build(app.view(), window, cache, renderer);
        let _ = interface.update(
            &[UiEvent::Mouse(event)],
            mouse::Cursor::Available(send),
            renderer,
            &mut iced_core::clipboard::Null,
            &mut said,
        );
        let typing = chat_focused(&mut interface, renderer);
        cache = interface.into_cache();
        if typing_settles(app.chat.composing, typing, pressing) {
            app.update(Message::Chat(chat::Msg::Composing(typing)));
        }
    }
    assert!(!app.chat.composing, "the click takes the focus away");
    assert!(
        said.iter()
            .any(|message| matches!(message, Message::Chat(chat::Msg::Send))),
        "{said:?}"
    );
}

#[test]
fn keys_have_short_names() {
    assert_eq!(key_name(KeyCode::KeyA), "A");
    assert_eq!(key_name(KeyCode::Digit5), "5");
    assert_eq!(key_name(KeyCode::F12), "F12");
    assert_eq!(key_name(KeyCode::CapsLock), "CapsLock");
    assert!(keycode_from_name(&key_name(KeyCode::CapsLock)).is_some());
    let keys = shortcut_keys(&Shortcuts {
        immersive: 'K',
        ..Shortcuts::default()
    });
    assert_eq!(keys.immersive, KeyCode::KeyK);
    assert_eq!(keys.overlay, KeyCode::KeyS);
    assert_eq!(keys.chat, KeyCode::KeyC);
    assert_eq!(keys.release, KeyCode::KeyR);
}

#[test]
fn the_arrows_turn_the_pictures_and_tab_never_leaves_the_viewer() {
    let step = |forward| ViewerKey::Step { forward };
    assert_eq!(viewer_key(KeyCode::ArrowLeft, false), step(false));
    assert_eq!(viewer_key(KeyCode::ArrowRight, false), step(true));
    assert_eq!(viewer_key(KeyCode::ArrowLeft, true), ViewerKey::Other);
    for modified in [false, true] {
        assert_eq!(viewer_key(KeyCode::Tab, modified), ViewerKey::Nothing);
        assert_eq!(viewer_key(KeyCode::Escape, modified), ViewerKey::Other);
    }
}

#[test]
fn the_renderer_can_ask_for_a_draw() {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let wake: crate::ui::video::Wake = Arc::new(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    });
    let shell = redraw_shell(&wake);
    shell.request_redraw();
    shell.invalidate_layout();
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 2);
}
