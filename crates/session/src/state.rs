use crate::{GuestId, SessionError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Host,
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionState {
    Idle,
    Connecting,
    Active,
    Paused,
    Closed,
}

impl SessionState {
    pub const fn can_transition_to(self, next: SessionState) -> bool {
        use SessionState::{Active, Closed, Connecting, Idle, Paused};
        matches!(
            (self, next),
            (Idle, Connecting)
                | (Connecting, Active)
                | (Active, Paused)
                | (Paused, Active)
                | (Idle | Connecting | Active | Paused, Closed)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Permissions {
    pub keyboard_mouse: bool,
    pub gamepad_slot: Option<u8>,
    pub voice: bool,
    pub gamepad_raw: bool,
}

impl Default for Permissions {
    fn default() -> Self {
        Self::VIEW_ONLY
    }
}

impl Permissions {
    pub const VIEW_ONLY: Permissions = Permissions {
        keyboard_mouse: false,
        gamepad_slot: None,
        voice: false,
        gamepad_raw: true,
    };

    pub const fn on_entry(muted: bool) -> Permissions {
        Permissions {
            voice: !muted,
            ..Self::VIEW_ONLY
        }
    }
}

pub trait Session: Send {
    fn role(&self) -> Role;

    fn state(&self) -> SessionState;

    fn start(&mut self) -> Result<(), SessionError>;

    fn set_paused(&mut self, paused: bool) -> Result<(), SessionError>;

    fn set_permissions(
        &mut self,
        guest: GuestId,
        permissions: Permissions,
    ) -> Result<(), SessionError>;

    fn kick(&mut self, guest: GuestId) -> Result<(), SessionError>;

    fn close(&mut self);
}
