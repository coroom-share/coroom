use super::*;

#[derive(Debug, Clone, Copy)]
pub enum Listed<'a> {
    Entry(&'a Entry),
    Outgoing(&'a Outgoing),
}

impl State {
    pub fn listed(&self, hidden: usize) -> Vec<Listed<'_>> {
        let mut waiting = self.pictures.outgoing.iter().peekable();
        let mut listed = Vec::new();
        for entry in self.entries.iter().skip(hidden) {
            let settled = |item: &&Outgoing| item.place.is_some_and(|place| place < entry.seq());
            while let Some(item) = waiting.next_if(settled) {
                listed.push(Listed::Outgoing(item));
            }
            listed.push(Listed::Entry(entry));
        }
        listed.extend(waiting.map(Listed::Outgoing));
        listed
    }

    pub(in crate::ui::screens::chat) fn settle(&mut self) {
        for at in 0..self.pictures.outgoing.len() {
            let item = &self.pictures.outgoing[at];
            if item.failed.is_none() {
                return;
            }
            if item.place.is_none() {
                self.pictures.outgoing[at].place = Some(self.take_seq());
            }
        }
    }
}

pub(in crate::ui::screens::chat) fn send_pictures(app: &mut App, text: String) -> Vec<Effect> {
    let now = app.now;
    let chat = &mut app.chat;
    chat.draft = text_editor::Content::new();
    chat.error = None;
    let clock = chat.clock(now, unix_ms_now());
    let mut text = Some(text);
    let mut parcels = Vec::new();
    chat.pictures.spare.clear();
    for item in std::mem::take(&mut chat.pictures.tray) {
        let Some(ready) = item.ready else {
            continue;
        };
        let text = text.take().unwrap_or_default();
        let outgoing = Outgoing {
            ticket: item.ticket,
            place: None,
            id: None,
            ready,
            pieces: pieces(&text),
            text,
            clock: clock.clone(),
            failed: None,
        };
        parcels.push(outgoing.parcel());
        chat.pictures.outgoing.push(outgoing);
    }
    vec![
        Effect::Picture(PictureJob::Send(parcels)),
        Effect::ChatToEnd,
    ]
}

pub(super) fn posted(
    app: &mut App,
    ticket: u64,
    result: Result<ChatImageId, String>,
) -> Vec<Effect> {
    let pictures = &mut app.chat.pictures;
    let unwanted = pictures.cancelled.remove(&ticket);
    let Some(at) = pictures.on_its_way(ticket) else {
        return Vec::new();
    };
    let failed = match result {
        Ok(id) => {
            pictures.outgoing[at].id = Some(id);
            if pictures.seen.contains_key(&id) {
                echoed(pictures, id);
                false
            } else if unwanted {
                return vec![Effect::Picture(PictureJob::Cancel(id))];
            } else {
                let state = pictures.early.get(&id).copied();
                state.is_some_and(|state| follow(pictures, id, &state))
            }
        }
        Err(_) if unwanted => {
            take_back(app, ticket);
            return Vec::new();
        }
        Err(reason) => {
            pictures.outgoing[at].failed = Some(reason);
            true
        }
    };
    app.chat.settle();
    if failed {
        tell_unsent(app);
    }
    Vec::new()
}

pub(super) fn follow(pictures: &mut Pictures, id: ChatImageId, state: &ChatImageState) -> bool {
    let mut outgoing = pictures.outgoing.iter_mut();
    let Some(item) = outgoing.find(|item| item.id == Some(id)) else {
        return false;
    };
    let failed = matches!(state, ChatImageState::Failed(_) | ChatImageState::Gone);
    item.failed = failed.then(|| t!("chat-image-error-send").to_owned());
    failed
}

pub(in crate::ui::screens::chat) fn tell_unsent(app: &mut App) {
    let text = t!("chat-image-error-unsent");
    if !drawn(app) && app.toasts.iter().all(|toast| toast.text != text) {
        app.toast(Tone::Error, text);
    }
}

pub(super) fn echoed(pictures: &mut Pictures, id: ChatImageId) {
    let Some(at) = pictures
        .outgoing
        .iter()
        .position(|item| item.id == Some(id))
    else {
        return;
    };
    let item = pictures.outgoing.remove(at);
    pictures.early.remove(&id);
    pictures.develop(id, Some(item.ready.still.clone()));
}

pub(super) fn retry(app: &mut App, ticket: u64) -> Vec<Effect> {
    let pictures = &mut app.chat.pictures;
    let Some(at) = pictures.on_its_way(ticket) else {
        return Vec::new();
    };
    if pictures.outgoing[at].failed.is_none() {
        return Vec::new();
    }
    let mut item = pictures.outgoing.remove(at);
    item.failed = None;
    item.place = None;
    let old = item.id.take();
    let parcel = item.parcel();
    pictures.outgoing.push(item);
    let mut effects = vec![
        Effect::Picture(PictureJob::Send(vec![parcel])),
        Effect::ChatToEnd,
    ];
    if let Some(old) = old {
        pictures.early.remove(&old);
        effects.push(Effect::Picture(PictureJob::Cancel(old)));
    }
    effects
}

impl Pictures {
    pub(super) fn on_its_way(&self, ticket: u64) -> Option<usize> {
        let mut outgoing = self.outgoing.iter();
        outgoing.position(|item| item.ticket == ticket)
    }
}
