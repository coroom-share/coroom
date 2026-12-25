use super::*;

#[derive(Debug)]
pub struct Viewer {
    pub id: ChatImageId,
    pub saving: bool,
    pub failed: bool,
    pub(super) asked: Option<u32>,
}

impl Viewer {
    fn new(id: ChatImageId) -> Self {
        Self {
            id,
            saving: false,
            failed: false,
            asked: None,
        }
    }
}

pub fn viewable(app: &App) -> Vec<ChatImageId> {
    let pictures = &app.chat.pictures;
    let open = pictures.viewer.as_ref().map(|viewer| viewer.id);
    let lost = |seen: &Seen| matches!(seen.trouble(), Some(Trouble::Broken | Trouble::Gone));
    let entries = app.chat.entries.iter().filter_map(Entry::picture);
    entries
        .filter(|id| open == Some(*id) || pictures.seen(*id).is_some_and(|seen| !lost(seen)))
        .collect()
}

pub fn viewed_line(app: &App) -> Option<(&ChatLine, &str)> {
    let wanted = app.chat.pictures.viewer.as_ref()?.id;
    app.chat.entries.iter().find_map(|entry| match entry {
        Entry::Message { line, clock, .. }
            if line.image.as_ref().is_some_and(|image| image.id == wanted) =>
        {
            Some((line, clock.as_str()))
        }
        _ => None,
    })
}

pub(super) fn show_large(app: &mut App, id: ChatImageId) -> Vec<Effect> {
    if app.chat.pictures.seen(id).is_none() {
        return Vec::new();
    }
    app.chat.pictures.viewer = Some(Viewer::new(id));
    let mut effects = blur(app);
    effects.extend(fetch(app, id));
    effects
}

pub(super) fn step(app: &mut App, forward: bool) -> Vec<Effect> {
    let all = viewable(app);
    let Some(viewer) = &app.chat.pictures.viewer else {
        return Vec::new();
    };
    let at = all.iter().position(|id| *id == viewer.id);
    match at {
        Some(at) if all.len() > 1 => {
            let next = if forward { at + 1 } else { at + all.len() - 1 };
            show_large(app, all[next % all.len()])
        }
        _ => Vec::new(),
    }
}

pub(super) fn save(app: &mut App) -> Vec<Effect> {
    let now = app.now;
    let Some((at, id, format)) = viewed_line(app).and_then(|(line, _)| {
        let image = line.image.as_ref()?;
        Some((line.at_unix_ms, image.id, image.format))
    }) else {
        return Vec::new();
    };
    if !app.chat.pictures.is_ready(id) {
        return Vec::new();
    }
    let place = place_in_second(app, at, id);
    let name = app.chat.file_name(now, at, place, format);
    match app.chat.pictures.viewer.as_mut() {
        Some(viewer) if !viewer.saving => {
            viewer.saving = true;
            vec![Effect::Picture(PictureJob::Save(id, name))]
        }
        _ => Vec::new(),
    }
}

fn place_in_second(app: &App, at_unix_ms: u64, id: ChatImageId) -> usize {
    let same = |entry: &&Entry| entry.at_unix_ms() / 1000 == at_unix_ms / 1000;
    let mut pictures = app
        .chat
        .entries
        .iter()
        .filter(same)
        .filter_map(Entry::picture);
    pictures.position(|picture| picture == id).unwrap_or(0)
}

pub(super) fn saved(app: &mut App, ok: bool) {
    if let Some(viewer) = app.chat.pictures.viewer.as_mut() {
        viewer.saving = false;
    }
    if !ok {
        app.toast(Tone::Error, t!("chat-image-error-save"));
    }
}

pub fn extension(format: ChatImageFormat) -> &'static str {
    match format {
        ChatImageFormat::Jpeg => "jpg",
        ChatImageFormat::Png => "png",
        ChatImageFormat::Gif => "gif",
    }
}
