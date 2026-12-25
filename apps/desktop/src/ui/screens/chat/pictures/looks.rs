use super::*;

impl Pictures {
    pub(in crate::ui::screens::chat) fn arrived(&mut self, line: &ChatLine, expected: bool) {
        let Some(picture) = &line.image else {
            return;
        };
        let id = picture.id;
        let state = match self.early.remove(&id) {
            _ if line.own => ChatImageState::Ready,
            Some(state) => state,
            None => ChatImageState::Waiting,
        };
        self.seen
            .entry(id)
            .or_insert_with(|| Seen::new(picture.clone(), state, expected));
        echoed(self, id);
    }

    pub(in crate::ui::screens::chat) fn history(&mut self, messages: &[ChatLine]) {
        let mut wanted = BTreeSet::new();
        for line in messages.iter().rev() {
            let expected = wanted.len() < CHAT_IMAGE_AUTO_HISTORY;
            if let Some(picture) = &line.image {
                wanted.insert(picture.id);
                self.arrived(line, expected);
            }
        }
        self.keep(&wanted);
    }

    pub(in crate::ui::screens::chat) fn cleared(&mut self) {
        self.keep(&BTreeSet::new());
    }

    pub(in crate::ui::screens::chat) fn state(
        &mut self,
        id: ChatImageId,
        state: &ChatImageState,
    ) -> bool {
        match self.seen.get_mut(&id) {
            Some(_) if matches!(state, ChatImageState::Sending { .. }) => false,
            Some(seen) => {
                let before = std::mem::replace(&mut seen.state, *state);
                if (before, *state) == (ChatImageState::Ready, ChatImageState::Waiting) {
                    seen.expected = false;
                }
                false
            }
            None => {
                self.early.insert(id, *state);
                follow(self, id, state)
            }
        }
    }
}

pub(super) fn fetch(app: &mut App, id: ChatImageId) -> Vec<Effect> {
    let Some(seen) = app.chat.pictures.seen.get_mut(&id) else {
        return Vec::new();
    };
    match seen.state {
        ChatImageState::Failed(ChatImageFailure::Invalid) => return Vec::new(),
        ChatImageState::Waiting | ChatImageState::Failed(_) => {}
        _ => return Vec::new(),
    }
    seen.expected = true;
    seen.state = ChatImageState::Waiting;
    vec![Effect::Picture(PictureJob::Fetch(id))]
}

pub(super) fn missing(app: &mut App, id: ChatImageId, state: ChatImageState) {
    let pictures = &mut app.chat.pictures;
    pictures.reels.retain(|(reel, _), _| *reel != id);
    if let Some(viewer) = pictures.viewer.as_mut().filter(|viewer| viewer.id == id) {
        viewer.asked = None;
        viewer.failed = false;
        viewer.saving = false;
    }
    if let Some(seen) = pictures.seen.get_mut(&id) {
        seen.state = state;
        seen.expected = false;
        if matches!(seen.still, Asked::Pending) {
            seen.still = Asked::Not;
        }
    }
}

pub(super) fn drawn(app: &App) -> bool {
    visible(app) && !app.guest.as_ref().is_some_and(|guest| guest.immersive)
}

pub fn due(app: &mut App) -> Vec<Effect> {
    let noticed = app
        .chat
        .bubbles
        .iter()
        .any(|bubble| bubble.line.image.is_some());
    let pictures = &app.chat.pictures;
    if !noticed
        && pictures.shown.is_empty()
        && pictures.reels.is_empty()
        && pictures.viewer.is_none()
        && pictures.larges.is_empty()
    {
        return Vec::new();
    }
    if app.chat.pictures.viewer.is_none() {
        app.chat.pictures.larges.clear();
    }
    let mut effects = ask_viewed(app);
    ask_looks(app, &mut effects);
    ask_reels(app, &mut effects);
    ask_large(app, &mut effects);
    effects
}

fn ask_viewed(app: &mut App) -> Vec<Effect> {
    let pictures = &app.chat.pictures;
    let viewed = pictures.viewer.as_ref().map(|viewer| viewer.id);
    let waits = |seen: &Seen| !seen.expected && matches!(seen.state, ChatImageState::Waiting);
    match viewed.filter(|id| pictures.seen(*id).is_some_and(waits)) {
        Some(id) => fetch(app, id),
        None => Vec::new(),
    }
}

fn ask_looks(app: &mut App, effects: &mut Vec<Effect>) {
    let chat = &mut app.chat;
    let pictures = &mut chat.pictures;
    let noticed = chat
        .bubbles
        .iter()
        .rev()
        .take(BUBBLES_SHOWN)
        .filter_map(|bubble| Some(bubble.line.image.as_ref()?.id));
    let wanted = pictures
        .shown
        .iter()
        .copied()
        .chain(noticed)
        .chain(pictures.viewer.as_ref().map(|viewer| viewer.id));
    for id in wanted {
        let Some(seen) = pictures.seen.get_mut(&id) else {
            continue;
        };
        if seen.still.here().is_none() && seen.blur.ask() {
            let preview = seen.picture.preview.clone();
            effects.push(Effect::Picture(PictureJob::Blur(id, preview)));
        }
        if matches!(seen.state, ChatImageState::Ready) && seen.still.ask() {
            let side = thumb_side(seen.picture.width, seen.picture.height);
            effects.push(Effect::Picture(PictureJob::Decode(id, Spot::Chat, side)));
        }
    }
}

fn ask_reels(app: &mut App, effects: &mut Vec<Effect>) {
    let pictures = &mut app.chat.pictures;
    let viewed = pictures.viewer.as_ref().map(|viewer| viewer.id);
    let shown = pictures.shown.iter().map(|id| (*id, Spot::Chat));
    let wanted: BTreeMap<(ChatImageId, Spot), u32> = shown
        .chain(viewed.map(|id| (id, Spot::Viewer)))
        .filter(|(id, _)| pictures.is_ready(*id))
        .filter_map(|(id, spot)| {
            let picture = &pictures.seen(id)?.picture;
            let side = match spot {
                Spot::Chat => thumb_side(picture.width, picture.height),
                Spot::Viewer => u32::from(picture.width.max(picture.height)),
            };
            is_animated(picture).then_some(((id, spot), side))
        })
        .collect();
    pictures.reels.retain(|key, _| wanted.contains_key(key));
    for ((id, spot), side) in wanted {
        pictures.reels.entry((id, spot)).or_insert_with(|| {
            effects.push(Effect::Picture(PictureJob::Play(id, spot, side)));
            Reel::Asked
        });
    }
}
