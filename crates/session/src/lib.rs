pub use coroom_audio as audio;
pub use coroom_capture as capture;
pub use coroom_codec as codec;
pub use coroom_input as input;
pub use coroom_transport as transport;

pub mod account;
pub mod latency;
pub mod lobby;
pub mod loopback;
pub mod preview;
pub mod readiness;
pub mod remote;
pub mod stats;
pub mod update;

mod error;
mod local;
mod state;

pub use coroom_input::GuestId;
pub use error::{ErrorKind, SessionError};
pub use local::LocalSession;
pub use state::{Permissions, Role, Session, SessionState};
