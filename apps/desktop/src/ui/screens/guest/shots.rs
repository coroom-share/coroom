use super::{Msg, NOTICE, PadLink, Phase, Stats, Tab};
use crate::ui::app::{App, Event, Message, Page};
use crate::ui::screens::chat;
use crate::ui::shots::{Builder, cursor, cursor_image, game_frame, safety, signed_in};
use crate::ui::video::VideoFeed;
use coroom_session::input::gamepad::{ConnectedPad, PadChoice, PadKey, PadKind, PadNote};
use coroom_session::latency::{AudioSummary, InputLatency, LatencyLedger, LinkSummary, Stage};
use coroom_session::remote::{QualityLevel, RoomMember, SessionEvent};
use coroom_transport::quic::Path;
use std::time::{Duration, Instant};

mod base;
mod builders;
mod pads;
mod stage;
mod stats;
mod talk;

pub(crate) use base::*;
pub(crate) use builders::*;
pub(crate) use pads::*;
pub(crate) use stage::*;
pub(crate) use stats::*;
pub(crate) use talk::*;
