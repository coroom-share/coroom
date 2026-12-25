use super::*;

pub(super) fn discard(app: &mut App, ticket: u64) -> Vec<Effect> {
    let pictures = &mut app.chat.pictures;
    let Some(at) = pictures.on_its_way(ticket) else {
        return Vec::new();
    };
    let item = &pictures.outgoing[at];
    let id = item.id;
    if item.failed.is_some() {
        take_back(app, ticket);
    } else if id.is_none() {
        pictures.cancelled.insert(ticket);
    }
    let cancel = id.map(|id| Effect::Picture(PictureJob::Cancel(id)));
    cancel.into_iter().collect()
}

pub(super) fn cancelled(app: &mut App, id: ChatImageId, stopped: bool) {
    let mut outgoing = app.chat.pictures.outgoing.iter();
    let item = outgoing.find(|item| stopped && item.id == Some(id));
    if let Some(ticket) = item.map(|item| item.ticket) {
        take_back(app, ticket);
    }
}

pub(super) fn take_back(app: &mut App, ticket: u64) {
    let pictures = &mut app.chat.pictures;
    let Some(at) = pictures.on_its_way(ticket) else {
        return;
    };
    let item = pictures.outgoing.remove(at);
    if let Some(id) = item.id {
        pictures.early.remove(&id);
    }
    app.chat.settle();
    app.chat.give_back(&item.text);
}
