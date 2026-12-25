use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Spot {
    Chat,
    Viewer,
}

#[derive(Debug)]
pub enum Reel {
    Asked,
    Running(Box<Strip>),
    Stopped,
}

impl Reel {
    pub fn frame(&self) -> Option<&Still> {
        match self {
            Reel::Running(strip) => strip.frame.as_ref(),
            Reel::Asked | Reel::Stopped => None,
        }
    }

    fn advance(&mut self, now: Instant) -> Option<Still> {
        let Reel::Running(strip) = self else {
            return None;
        };
        strip.advance(now).unwrap_or_else(|_| {
            *self = Reel::Stopped;
            None
        })
    }

    pub(super) fn uploaded(&mut self, large: Option<&Large>) -> bool {
        let Reel::Running(strip) = self else {
            return false;
        };
        let Some(next) = strip.next.as_mut().filter(|_| strip.uploading) else {
            return false;
        };
        let Some(large) = large else {
            *self = Reel::Stopped;
            return true;
        };
        let same = next.still.handle.id() == large.still.handle.id();
        if same {
            next.still = large.still.clone();
            strip.uploading = false;
        }
        same
    }
}

fn upload(id: ChatImageId, still: Option<Still>) -> Option<Effect> {
    let still = still?;
    let side = still.width.max(still.height);
    Some(Effect::Picture(PictureJob::Upload(Large {
        id,
        side,
        still,
    })))
}

impl Pictures {
    pub fn frame(&self, id: ChatImageId, spot: Spot) -> Option<&Still> {
        self.reels.get(&(id, spot))?.frame()
    }
}

pub(super) fn rolling(
    app: &mut App,
    id: ChatImageId,
    spot: Spot,
    frames: Option<Frames>,
) -> Vec<Effect> {
    let now = app.now;
    let Some(reel) = app.chat.pictures.reels.get_mut(&(id, spot)) else {
        return Vec::new();
    };
    *reel = frames.map_or(Reel::Stopped, |frames| {
        Reel::Running(Box::new(Strip::new(frames, now)))
    });
    upload(id, reel.advance(now)).into_iter().collect()
}

fn plays(app: &App, spot: Spot) -> bool {
    let viewing = app.chat.pictures.viewer.is_some();
    if app.window_hidden || !app.chat.window_focused || viewing != (spot == Spot::Viewer) {
        return false;
    }
    let motion = app.motion();
    let taken = app.guest.as_ref().is_some_and(guest::State::input_taken);
    spot == Spot::Viewer || !(taken || motion.is_reduced() || motion.is_off())
}

pub fn next_frame(app: &App) -> Option<Instant> {
    app.chat
        .pictures
        .reels
        .iter()
        .filter(|((_, spot), _)| plays(app, *spot))
        .filter_map(|(_, reel)| match reel {
            Reel::Running(strip) => strip.deadline(),
            _ => None,
        })
        .min()
}

pub fn advance(app: &mut App) -> Vec<Effect> {
    if app.chat.pictures.reels.is_empty() {
        return Vec::new();
    }
    let now = app.now;
    let playing = [Spot::Chat, Spot::Viewer].map(|spot| (spot, plays(app, spot)));
    let reels = &mut app.chat.pictures.reels;
    reels
        .iter_mut()
        .filter(|((_, spot), _)| playing.contains(&(*spot, true)))
        .filter_map(|((id, _), reel)| upload(*id, reel.advance(now)))
        .collect()
}
