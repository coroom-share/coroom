use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::audio::GameCapture;
use coroom_session::audio::apps::{AppFilter, PlayingApp, normalize};
use coroom_session::capture::{CaptureTarget, PickedShare, ShareChoice, ShareKind};
use coroom_session::remote::{
    CandidateOutcome, GuestStatus, PadTransport, QualityLevel, SessionEvent,
};
use coroom_session::{GuestId, Permissions};
use coroom_ui::Element;
use coroom_ui::animate::{Collapse, Shift};
use coroom_ui::avatar::{SeatNames, SeatRow, Seated, seat_lamp, seat_row};
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::motion::{EXIT_EASING, Motion, Reveal, Token};
use coroom_ui::sound::{Cue, cue};
use coroom_ui::style::{
    ButtonClass, ContainerClass, ProgressClass, SliderClass, Surface, SvgClass, TextClass,
};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{seat, size, space, text as type_size};
use coroom_ui::widget::{self as ui, CodeSize, Kind};
use iced_core::alignment::Horizontal;
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding, Radians, Rotation, Vector};
use iced_widget::{Column, Row, button, checkbox, container, progress_bar, rule};

use super::settings::Applies;
use super::{chat, settings};
use crate::portal::RestoreTokens;
use crate::ui::app::{
    App, AudioDevice, Dialog, Effect, Event, HostRequest, HostVoice, JOIN_REQUEST_TTL, Load,
    Message, Page, Screen, quality_tone,
};
use crate::ui::avatars;
use crate::ui::settings::{
    CodecChoice, DEFAULT_VOICE_VOLUME, EncoderChoice, FPS_CHOICES, KnownPeer, MAX_VOICE_VOLUME,
    QualityPreset, RememberedApp, Resolution, Video, VideoOption, When, voice_gain,
};
use crate::ui::stats;
use crate::ui::video::{VideoFeed, video_view};

mod actions;
mod alert;
mod choice;
mod codecs;
mod events;
mod events_room;
mod labels;
mod msg;
mod room;
mod session;
mod session_guests;
mod share;
pub(crate) mod shots;
mod state;
mod tick;
mod update;
mod update_room;
mod video;
mod view;

pub use actions::*;
pub use alert::*;
pub use choice::*;
pub use codecs::*;
pub use events::*;
use events_room::*;
pub use labels::*;
pub use msg::*;
pub use room::*;
use session::*;
use session_guests::*;
pub use share::*;
pub use state::*;
pub use tick::*;
pub use update::*;
use update_room::*;
use video::*;
pub use view::*;

#[cfg(test)]
mod tests;
