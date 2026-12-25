use super::*;

pub const TRAY_MAX: usize = 4;

const TRIED_MAX: usize = 20;

pub fn accepts(app: &App) -> bool {
    active(app) && app.chat.ready
}

pub(super) fn pick(app: &mut App) -> Vec<Effect> {
    if !(accepts(app) && app.chat.pictures.can_pick()) {
        return Vec::new();
    }
    let pictures = &mut app.chat.pictures;
    let ticket = pictures.ticket();
    pictures.picking = Some(ticket);
    vec![Effect::Picture(PictureJob::Pick(ticket))]
}

pub(super) fn picked(app: &mut App, ticket: u64, offered: Vec<Offered>) -> Vec<Effect> {
    let picking = &mut app.chat.pictures.picking;
    if picking.take_if(|picking| *picking == ticket).is_none() {
        return Vec::new();
    }
    if offered.is_empty() && drawn(app) {
        return focus(app);
    }
    attach(app, offered)
}

pub(super) fn drag(app: &mut App, event: DropEvent) -> Vec<Effect> {
    app.chat.pictures.dropping = match &event {
        DropEvent::Entered => accepts(app) && drawn(app) && app.chat.pictures.viewer.is_none(),
        DropEvent::Left | DropEvent::Dropped(_) => false,
    };
    match event {
        DropEvent::Dropped(offered) if active(app) => {
            let mut effects = attach(app, one_picture(offered));
            effects.push(Effect::FocusWindow);
            effects
        }
        _ => Vec::new(),
    }
}

fn attach(app: &mut App, offered: Vec<Offered>) -> Vec<Effect> {
    if offered.is_empty() || !active(app) {
        return Vec::new();
    }
    app.chat.pictures.viewer = None;
    app.chat.pictures.send_when_ready = false;
    let mut effects = if drawn(app) {
        focus(app)
    } else {
        super::open(app)
    };
    effects.extend(fill(app, offered));
    effects
}

pub(super) fn fill(app: &mut App, mut offered: Vec<Offered>) -> Vec<Effect> {
    let chat = &mut app.chat;
    if !chat.ready {
        chat.error = Some(t!("chat-waiting-keys-short").to_owned());
        return Vec::new();
    }
    offered.truncate(TRIED_MAX);
    chat.pictures.spare = offered.into();
    let effects = seat(&mut chat.pictures);
    let left_out = !chat.pictures.spare.is_empty();
    chat.error = left_out.then(|| t!("chat-image-limit").to_owned());
    effects
}

fn seat(pictures: &mut Pictures) -> Vec<Effect> {
    let free = TRAY_MAX - pictures.tray.len();
    let taken = free.min(pictures.spare.len());
    let seated: Vec<Offered> = pictures.spare.drain(..taken).collect();
    let mut sources = Vec::new();
    for offered in seated {
        let ticket = pictures.ticket();
        let ready = None;
        pictures.tray.push(Attachment { ticket, ready });
        let offered = Arc::new(offered);
        sources.push(Source { ticket, offered });
    }
    if sources.is_empty() {
        return Vec::new();
    }
    vec![Effect::Picture(PictureJob::Prepare(sources))]
}

fn focus(app: &mut App) -> Vec<Effect> {
    if app.chat.ready {
        app.chat.composing = true;
        vec![Effect::FocusChat(true)]
    } else {
        Vec::new()
    }
}

pub(super) fn prepared(
    app: &mut App,
    ticket: u64,
    ready: Result<Arc<Ready>, LoadError>,
) -> Vec<Effect> {
    let chat = &mut app.chat;
    let pictures = &mut chat.pictures;
    let Some(at) = pictures.tray.iter().position(|item| item.ticket == ticket) else {
        return Vec::new();
    };
    match ready {
        Ok(ready) => pictures.tray[at].ready = Some(ready),
        Err(err) => {
            pictures.tray.remove(at);
            pictures.send_when_ready = false;
            chat.error = Some(prepare_text(&err).to_owned());
            return seat(pictures);
        }
    }
    leave(app)
}

pub(super) fn detach(app: &mut App, ticket: u64) -> Vec<Effect> {
    let chat = &mut app.chat;
    chat.pictures.tray.retain(|item| item.ticket != ticket);
    chat.pictures.spare.clear();
    chat.pictures.send_when_ready = false;
    chat.error = None;
    focus(app)
}

pub fn prepare_text(err: &LoadError) -> &'static str {
    match err {
        LoadError::Picture(PictureError::Unsupported) => t!("chat-image-error-format"),
        LoadError::Picture(PictureError::TooLarge) => t!("chat-error-image-too-large"),
        LoadError::Picture(PictureError::Encode) => t!("chat-error-image-invalid"),
        LoadError::Picture(PictureError::Corrupt) | LoadError::Unreadable(_) => {
            t!("chat-image-error-read")
        }
    }
}
