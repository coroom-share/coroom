use super::*;

pub const LARGES_KEPT: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Large {
    pub id: ChatImageId,
    pub side: u32,
    pub still: Still,
}

impl Pictures {
    pub fn large(&self, id: ChatImageId) -> Option<&Large> {
        self.larges.iter().find(|large| large.id == id)
    }

    fn keep_large(&mut self, large: Large) {
        self.larges.retain(|kept| kept.id != large.id);
        self.larges.push(large);
        if self.larges.len() > LARGES_KEPT {
            self.larges.remove(0);
        }
    }
}

pub(super) fn ask_large(app: &mut App, effects: &mut Vec<Effect>) {
    let stage = viewer_stage(app.window);
    let density = app.scale;
    let pictures = &mut app.chat.pictures;
    let Some(viewer) = &mut pictures.viewer else {
        return;
    };
    let Some(seen) = pictures.seen.get(&viewer.id) else {
        return;
    };
    let have = pictures.larges.iter().find(|large| large.id == viewer.id);
    let picture = &seen.picture;
    let reel = pictures.reels.get(&(viewer.id, Spot::Viewer));
    let plays = is_animated(picture) && !matches!(reel, Some(Reel::Stopped));
    if viewer.asked.is_some() || plays || !matches!(seen.state, ChatImageState::Ready) {
        return;
    }
    let side = viewer_side(picture.width, picture.height, stage, density);
    if have.is_none_or(|large| large.side < side) {
        viewer.asked = Some(side);
        effects.push(Effect::Picture(PictureJob::Decode(
            viewer.id,
            Spot::Viewer,
            side,
        )));
    }
}

pub(super) fn enlarged(
    app: &mut App,
    id: ChatImageId,
    side: u32,
    still: Option<Still>,
) -> Vec<Effect> {
    let large = still.map(|still| Large { id, side, still });
    match large {
        Some(large) if large.still.bytes() >= UPLOAD_AT_ONCE => {
            vec![Effect::Picture(PictureJob::Upload(large))]
        }
        large => {
            uploaded(app, id, large);
            Vec::new()
        }
    }
}

pub(super) fn uploaded(app: &mut App, id: ChatImageId, large: Option<Large>) {
    let pictures = &mut app.chat.pictures;
    let mut reels = pictures.reels.iter_mut();
    if reels.any(|((reel_id, _), reel)| *reel_id == id && reel.uploaded(large.as_ref())) {
        return;
    }
    let Some(viewer) = pictures.viewer.as_mut().filter(|viewer| viewer.id == id) else {
        return;
    };
    match large {
        Some(large) if viewer.asked == Some(large.side) => {
            viewer.asked = None;
            pictures.keep_large(large);
        }
        Some(_) => {}
        None => viewer.failed = viewer.asked.is_some(),
    }
}
