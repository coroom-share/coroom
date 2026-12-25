use super::layers::*;
use super::probe::*;
use super::*;

#[test]
fn the_guest_panel_keeps_its_scroll_and_focus_as_layers_come_and_go() {
    let _serial = serial();
    let Some(mut shots) = shots() else {
        return;
    };
    let renderer = shots.renderer();
    let mut scrolled = 0;
    let mut focused = 0;
    for scene in scenes() {
        let name = scene.name.clone();
        if !["14-people-dark", "14-connection-dark", "14-chat-dark"].contains(&name.as_str()) {
            continue;
        }
        let mut app = scene.app;
        let chat_tab = name.starts_with("14-chat");
        let (_, cache) = probe(renderer, &app, Cache::new());
        let mut cache = if chat_tab {
            let mut focus = operation::focusable::focus(Id::new(chat::INPUT_ID));
            frame(renderer, &app, cache, &mut focus)
        } else {
            let mut scroll = Probe {
                to: Some(OFFSET),
                ..Probe::default()
            };
            frame(renderer, &app, cache, &mut scroll)
        };
        let (before, next) = probe(renderer, &app, cache);
        cache = next;
        if chat_tab {
            assert_eq!(before.focused, 1, "{name}: el campo del chat tiene el foco");
            focused += 1;
        } else {
            assert!(
                before.offset.is_some_and(|offset| offset > 0.0),
                "{name}: el panel se desplaza ({:?})",
                before.offset
            );
            scrolled += 1;
        }
        for (what, on, off) in TOGGLES {
            for (step, change) in [("aparece", on), ("desaparece", off)] {
                change(&mut app);
                let (after, next) = probe(renderer, &app, cache);
                cache = next;
                if chat_tab {
                    assert_eq!(
                        after.focused, 1,
                        "{name}: {what} {step} y el chat pierde el foco"
                    );
                } else {
                    assert_eq!(
                        after.offset, before.offset,
                        "{name}: {what} {step} y el panel vuelve arriba"
                    );
                }
            }
        }
    }
    assert!(scrolled >= 2 && focused >= 1, "faltan escenas del panel");
}

#[test]
fn the_waiting_room_keeps_its_scroll_when_bubbles_arrive() {
    let _serial = serial();
    let Some(mut shots) = shots() else {
        return;
    };
    let renderer = shots.renderer();
    let scene = scenes()
        .into_iter()
        .find(|scene| scene.name == "12-estimate-dark")
        .expect("escena de la sala de espera");
    let mut app = scene.app;
    assert!(app.chat.bubbles.is_empty(), "sin burbujas al empezar");
    let (_, cache) = probe(renderer, &app, Cache::new());
    let mut scroll = Probe {
        to: Some(OFFSET),
        ..Probe::default()
    };
    let cache = frame(renderer, &app, cache, &mut scroll);
    let (before, cache) = probe(renderer, &app, cache);
    assert!(
        before.offset.is_some_and(|offset| offset > 0.0),
        "los pasos se desplazan ({:?})",
        before.offset
    );
    app.update(Message::Event(Event::Guest(SessionEvent::ChatMessage(
        ChatLine {
            author: ChatAuthor {
                guest: 0,
                leaf: 0,
                name: "Bea".to_owned(),
            },
            text: "¿me oís?".to_owned(),
            at_unix_ms: 1_000,
            own: false,
            image: None,
        },
    ))));
    assert!(!app.chat.bubbles.is_empty(), "llega una burbuja");
    let (after, _) = probe(renderer, &app, cache);
    assert_eq!(
        after.offset, before.offset,
        "al llegar la burbuja los pasos vuelven arriba"
    );
}
