use super::*;

pub(super) fn chat_members(app: &mut App) {
    if let Some(state) = app.guest.as_mut() {
        state.members = vec![
            member(0, 0, "Bea", false),
            member(1, 1, "Ana", true),
            member(2, 2, "Carla", false),
        ];
    }
}

pub(crate) fn guest_chat(app: &mut App) {
    video(app);
    chat_members(app);
    chat::shots::conversation(app);
    app.update(Message::Guest(Msg::TogglePanel(Tab::Chat)));
    app.chat.composing = false;
    settled(app);
}

pub(crate) fn guest_bubbles(app: &mut App) {
    video(app);
    chat_members(app);
    chat::shots::conversation(app);
    let now = app.now;
    for (guest, name, text) in [
        (
            2,
            "Carla",
            crate::ui::shots::sample(
                "no mic for me today, I’ll type here 🙃",
                "yo sin micro hoy, os escribo por aquí 🙃",
            ),
        ),
        (
            0,
            "Bea",
            crate::ui::shots::sample(
                "Ready, come in. Build guide: coroom.example.com/guide",
                "Listo, entrad. Guía de la build: coroom.example.com/guia",
            ),
        ),
    ] {
        app.update(Message::Event(Event::Guest(SessionEvent::ChatMessage(
            chat::shots::line(guest, name, text, 4, false),
        ))));
    }
    for bubble in &mut app.chat.bubbles {
        bubble.at = now;
    }
}

pub(super) fn member(guest: u32, leaf: u32, name: &str, you: bool) -> RoomMember {
    RoomMember {
        guest,
        leaf,
        name: name.to_owned(),
        you,
        user: match name {
            "Ana" => 1,
            "Bea" => 2,
            "Carla" => 3,
            _ => 4,
        },
        avatar: crate::ui::shots::sample_avatar(name),
    }
}

pub(super) fn speaking(app: &mut App, who: &[&str]) {
    if let Some(stats) = app.guest.as_mut().and_then(|state| state.stats.as_mut()) {
        let audio = stats.summary.audio.get_or_insert_with(|| AudioSummary {
            tracks: Vec::new(),
            av: None,
            speaking: Vec::new(),
            status: String::new(),
        });
        audio.speaking = who.iter().map(|name| (*name).to_owned()).collect();
    }
}

pub(crate) fn guest_talking(app: &mut App) {
    guest_people(app);
    app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, 0, "Bea", false),
        member(1, 1, "Ana", true),
        member(2, 2, "Carla", false),
        member(3, 3, "Dani", false),
    ]))));
    speaking(app, &["guest 3"]);
    let stats = app.guest.as_ref().and_then(|state| state.stats.clone());
    if let Some(stats) = stats {
        app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    }
    speaking(app, &["host", "guest 2", "guest 3"]);
    app.update(Message::Guest(Msg::ClosePanel));
    still(app);
    settled(app);
}

pub(crate) fn known_host(app: &mut App) {
    let you = app
        .account
        .as_ref()
        .map(|account| account.display_name.clone());
    let Some(state) = app.guest.as_mut() else {
        return;
    };
    if !state.members.is_empty() {
        return;
    }
    let Some(host) = state.host_name.clone() else {
        return;
    };
    state.members = vec![member(0, 0, &host, false)];
    if let Some(you) = you {
        state.members.push(member(1, 1, &you, true));
    }
}
