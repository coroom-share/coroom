use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::input::capture::Allowed;
use coroom_session::input::gamepad::{ConnectedPad, PadChoice, PadKey, PadKind, PadLooks};
use coroom_session::latency::{AudioTrack, LatencySummary};
use coroom_session::remote::{
    HostPadState, PadReport, QualityLevel, RoomMember, SessionEvent, talker_label,
};
use coroom_transport::Path;
use coroom_ui::Element;
use coroom_ui::animate::Shift;
use coroom_ui::avatar::{SeatNames, SeatRow, Seated, seat_row};
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::motion::{EXIT_EASING, Motion, Token};
use coroom_ui::sound::{Cue, cue};
use coroom_ui::style::{ButtonClass, ContainerClass, SliderClass, SvgClass, TextClass};
use coroom_ui::theme::{Palette, Tone};
use coroom_ui::tokens::{motion, seat, size, space, text as type_size};
use coroom_ui::widget::{self as ui, CodeSize, Kind};
use iced_core::alignment::{Horizontal, Vertical};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding, Vector};
use iced_widget::{Column, button, center, container, row, scrollable, stack, text};

use super::chat::{self, Surface};
use super::host::Takeover;
use super::{diagnostics, settings};
use crate::ui::app::{
    App, Dialog, Effect, EndKind, Event, HEADERBAR_HEIGHT, Message, Page, RAIL_MIC_ID, Screen,
    quality_description, quality_label, quality_tone,
};
use crate::ui::avatars;
use crate::ui::settings::{DEFAULT_VOICE_VOLUME, KnownPeer, MAX_VOICE_VOLUME, voice_gain};
use crate::ui::stats;
use crate::ui::video::{VideoFeed, video_view};

mod alert;
mod beside;
mod consts;
mod devices;
mod events;
mod lifecycle;
mod pad;
mod pad_status;
mod pill;
mod session;
pub(crate) mod shots;
mod stalled;
mod state;
mod state_bar;
mod state_flags;
mod talking;
mod trouble;
mod types;
mod update;
mod update_pads;
mod update_room;
mod update_voice;
mod view_bar;
mod view_bar_tail;
mod view_connecting;
mod view_connection;
mod view_connection_parts;
mod view_hints;
mod view_panel;
mod view_parts;
mod view_people;
mod view_person;
mod view_picker;
mod view_pill;
mod view_rail;
mod view_stage;
mod view_steps;
mod view_talking;
mod view_video;
mod view_waiting;

pub use alert::*;
pub use beside::*;
pub use consts::*;
pub use devices::*;
pub use events::*;
pub use lifecycle::*;
pub use pad::*;
pub use pad_status::*;
pub use pill::*;
use session::*;
pub use stalled::*;
pub use state::*;
use state_bar::*;
pub use talking::*;
pub use trouble::*;
pub use types::*;
pub use update::*;
use update_pads::*;
use update_room::*;
use update_voice::*;
use view_bar::*;
use view_bar_tail::*;
use view_connecting::*;
use view_connection::*;
use view_connection_parts::*;
pub use view_hints::*;
pub use view_panel::*;
use view_parts::*;
use view_people::*;
use view_person::*;
use view_picker::*;
pub use view_pill::*;
pub use view_rail::*;
use view_stage::*;
use view_steps::*;
use view_talking::*;
use view_video::*;
pub use view_waiting::*;

#[cfg(test)]
mod tests;
