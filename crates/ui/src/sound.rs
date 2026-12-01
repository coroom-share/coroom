use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cue {
    Hover { x: f32 },
    Press,
    Confirm,
    Toggle(bool),
    Open,
    Close,
    Navigate,
    Copied,
    Error,
}

type Player = Arc<dyn Fn(Cue) + Send + Sync>;

static PLAYER: RwLock<Option<Player>> = RwLock::new(None);

pub fn set_player(player: Option<Player>) {
    if let Ok(mut slot) = PLAYER.write() {
        *slot = player;
    }
}

pub fn cue(cue: Cue) {
    let player = PLAYER.read().ok().and_then(|slot| slot.clone());
    if let Some(player) = player {
        player(cue);
    }
}
