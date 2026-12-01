use super::*;

pub(super) const GROUP_GAP: f32 = space::L;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub adding: bool,
    pub add_name: String,
    pub add_error: Option<String>,
    pub busy: bool,
    pub show_offline: bool,
    pub offline_at: Option<Instant>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    ToggleAdd,
    AddName(String),
    Add,
    Accept(u64),
    Decline(u64),
    Remove { user: u64, name: String },
    Reload,
    ToggleOffline,
}
