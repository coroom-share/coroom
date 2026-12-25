use coroom_session::remote::{ChatImageFailure, ChatLine};

use super::*;
use crate::ui::app::Effect;
use crate::ui::screens::chat::{
    ChatImageFormat, ChatImageState, Msg, Offered, PictureJob, PictureMsg, Spot, blurred,
};
use crate::ui::screens::guest;
use crate::ui::shots::sample;

pub(super) fn guest_room(app: &mut App) {
    guest::shots::video(app);
    guest::shots::chat_members(app);
    app.update(Message::Guest(guest::Msg::TogglePanel(guest::Tab::Chat)));
    app.chat.composing = false;
    app.chat.entries.clear();
    guest::shots::settled(app);
}

pub(super) fn session(app: &mut App, event: SessionEvent) {
    app.update(Message::Event(if app.guest.is_some() {
        Event::Guest(event)
    } else {
        Event::Host(event)
    }));
}

pub(super) fn tell(app: &mut App, msg: PictureMsg) -> Vec<Effect> {
    app.update(Message::Chat(Msg::Picture(msg)))
}

pub(super) fn pick(app: &mut App, offered: Vec<Offered>) -> Vec<Effect> {
    let asked = tell(app, PictureMsg::Attach);
    let ticket = asked.iter().find_map(|effect| match effect {
        Effect::Picture(PictureJob::Pick(ticket)) => Some(*ticket),
        _ => None,
    });
    ticket.map_or_else(Vec::new, |ticket| {
        tell(app, PictureMsg::Picked(ticket, offered))
    })
}

pub(super) fn picture_line(
    guest: u32,
    name: &str,
    text: &str,
    minutes: u64,
    sample: &Sample,
) -> ChatLine {
    ChatLine {
        image: Some(sample.picture(ChatImageFormat::Png)),
        ..line(guest, name, text, minutes, false)
    }
}

pub(super) fn say(app: &mut App, line: ChatLine) {
    app.chat.set_utc_offset(0, app.now);
    session(app, SessionEvent::ChatMessage(line));
}

pub(super) fn arrive(app: &mut App, line: ChatLine, sample: &Sample) {
    let id = sample.id;
    blur(app, line, sample, ChatImageState::Ready);
    let still = Some(sample.still());
    tell(app, PictureMsg::Decoded(id, Spot::Chat, 0, still));
}

pub(super) fn pictures(app: &mut App) {
    let (map, meal) = (Sample::map(1), Sample::meal(2));
    let host = app.guest.is_none();
    let route = sample(
        "starting in 2 min, look at the route",
        "arranco en 2 min, mirad la ruta",
    );
    let mut first = picture_line(0, if host { "" } else { "Bea" }, route, 0, &map);
    first.own = host;
    arrive(app, first, &map);
    if host {
        let longer = sample(
            "that one is longer, but fine",
            "esa es más larga, pero vale",
        );
        say(app, line(2, "Carla", longer, 2, false));
        return;
    }
    let food = sample("food is here", "ha llegado la comida");
    arrive(app, picture_line(2, "Carla", food, 2, &meal), &meal);
    let wait = sample("ha ha ok, we’ll wait", "jaja vale, te esperamos");
    say(app, line(1, "Ana", wait, 3, true));
}

pub(super) fn blur(app: &mut App, line: ChatLine, sample: &Sample, state: ChatImageState) {
    say(app, line);
    let preview = sample.picture(ChatImageFormat::Png).preview;
    tell(app, PictureMsg::Blurred(sample.id, blurred(&preview)));
    let id = sample.id;
    session(app, SessionEvent::ChatImage { id, state });
}

pub(super) fn arriving(app: &mut App) {
    let (map, meal) = (Sample::map(1), Sample::meal(2));
    app.chat.set_utc_offset(0, app.now);
    let old = picture_line(2, "Carla", "", 2, &meal);
    let newer = (10..18).map(|id| picture_line(2, "Carla", "", 3, &Sample::meal(id)));
    let messages = std::iter::once(old.clone()).chain(newer).collect();
    session(app, SessionEvent::ChatHistory { messages });
    let messages = vec![old];
    session(app, SessionEvent::ChatHistory { messages });
    let preview = meal.picture(ChatImageFormat::Png).preview;
    tell(app, PictureMsg::Blurred(meal.id, blurred(&preview)));
    let (received, total) = (38, 100);
    let state = ChatImageState::Fetching { received, total };
    blur(app, picture_line(2, "Carla", "", 7, &map), &map, state);
}

pub(super) fn gone(app: &mut App) {
    let (map, meal) = (Sample::map(1), Sample::meal(2));
    let old = picture_line(2, "Carla", "", 2, &meal);
    blur(app, old, &meal, ChatImageState::Gone);
    let state = ChatImageState::Failed(ChatImageFailure::Fetch);
    let host = app.guest.is_none();
    let (guest, name) = if host { (2, "Carla") } else { (0, "Bea") };
    blur(app, picture_line(guest, name, "", 7, &map), &map, state);
}

pub(super) fn notices(app: &mut App) {
    let (map, meal) = (Sample::map(1), Sample::meal(2));
    let route = sample(
        "this is the route: along the coast, not over the bridge",
        "esta es la ruta: por la costa, no por el puente",
    );
    arrive(app, picture_line(0, "Bea", route, 4, &map), &map);
    arrive(app, picture_line(2, "Carla", "", 4, &meal), &meal);
}

pub(super) fn broken(app: &mut App) {
    let map = Sample::map(1);
    let line = picture_line(2, "Carla", "", 4, &map);
    blur(app, line, &map, ChatImageState::Ready);
    tell(app, PictureMsg::Decoded(map.id, Spot::Chat, 0, None));
}

pub(super) fn lose(app: &mut App, state: ChatImageState) {
    let id = Sample::map(1).id;
    tell(app, PictureMsg::Open(id));
    session(app, SessionEvent::ChatImage { id, state });
    app.overlay_since = None;
}

pub(super) fn viewer(app: &mut App) {
    pictures(app);
    let map = Sample::map(1);
    let asked = tell(app, PictureMsg::Open(map.id));
    for effect in asked {
        if let Effect::Picture(PictureJob::Decode(id, Spot::Viewer, side)) = effect {
            let still = Some(map.large());
            tell(app, PictureMsg::Decoded(id, Spot::Viewer, side, still));
        }
    }
    app.overlay_since = None;
}
