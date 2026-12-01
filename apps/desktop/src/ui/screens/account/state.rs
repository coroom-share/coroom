use super::*;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub details: bool,
    pub details_at: Option<Instant>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    ToggleDetails,
}
