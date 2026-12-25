use super::*;

const PASTE_PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy)]
pub struct Pasting {
    ticket: u64,
    since: Instant,
    awaited: bool,
}

pub(super) fn one_picture(mut offered: Vec<Offered>) -> Vec<Offered> {
    let is_file = |form: &Offered| matches!(form, Offered::File(_));
    if offered.first().is_some_and(is_file) {
        offered.retain(is_file);
    } else {
        offered.truncate(1);
    }
    offered
}

pub(super) fn paste(app: &mut App) -> Vec<Effect> {
    let since = app.now;
    let pictures = &mut app.chat.pictures;
    let busy = |pasting: Pasting| since.duration_since(pasting.since) < PASTE_PATIENCE;
    if pictures.pasting.is_some_and(busy) {
        return Vec::new();
    }
    let ticket = pictures.ticket();
    pictures.pasting = Some(Pasting {
        ticket,
        since,
        awaited: true,
    });
    pictures.send_when_ready = false;
    vec![Effect::Picture(PictureJob::Paste(ticket))]
}

pub(super) fn pasted(app: &mut App, ticket: u64, offered: Vec<Offered>) -> Vec<Effect> {
    if !app.chat.pictures.pastes(ticket) {
        return Vec::new();
    }
    app.chat.pictures.pasting = None;
    let effects = fill(app, one_picture(offered));
    if app.chat.error.is_some() {
        app.chat.pictures.send_when_ready = false;
    }
    effects
}

pub(super) fn no_picture(app: &App, ticket: u64, late: bool) -> Vec<Effect> {
    if app.chat.pictures.pastes(ticket) {
        vec![Effect::PasteText { late }]
    } else {
        Vec::new()
    }
}

pub(super) fn pasted_text(app: &mut App, text: Option<String>, late: bool) -> Vec<Effect> {
    let chat = &mut app.chat;
    let pasting = chat.pictures.pasting.take();
    match text.filter(|text| !text.is_empty()) {
        Some(text) => {
            let paste = text_editor::Edit::Paste(Arc::new(text));
            chat.draft.perform(text_editor::Action::Edit(paste));
            chat.error = None;
        }
        None if late && pasting.is_some_and(|pasting| pasting.awaited) => {
            chat.error = Some(t!("chat-image-error-read").to_owned());
            chat.pictures.send_when_ready = false;
        }
        None => {}
    }
    leave(app)
}

pub(super) fn leave(app: &mut App) -> Vec<Effect> {
    let pictures = &mut app.chat.pictures;
    if !pictures.waits() && std::mem::take(&mut pictures.send_when_ready) {
        return super::send(app);
    }
    Vec::new()
}

impl Pictures {
    fn pastes(&self, ticket: u64) -> bool {
        self.pasting.is_some_and(|pasting| pasting.ticket == ticket)
    }

    fn waits(&self) -> bool {
        self.pasting.is_some_and(|pasting| pasting.awaited) || self.preparing()
    }

    pub(in crate::ui::screens::chat) fn send_later(&mut self) -> bool {
        if let Some(pasting) = self.pasting.as_mut().filter(|_| self.send_when_ready) {
            pasting.awaited = false;
        }
        self.send_when_ready = self.waits();
        self.send_when_ready
    }
}
