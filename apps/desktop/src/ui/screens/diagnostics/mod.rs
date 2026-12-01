use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::time::Instant;

use coroom_session::GuestId;
use coroom_session::latency::{InputLatency, LatencySummary, SpanStats, Stage};
use coroom_session::remote::{
    CandidateClass, CandidateOutcome, CandidateReport, GuestStatus, SessionEvent,
};
use coroom_transport::connect::{PUNCH_TIMEOUT, candidate_class};
use coroom_transport::nat::{MappingOutcome, MappingReport};
use coroom_transport::quic::Path;
use coroom_ui::Element;
use coroom_ui::avatar::seat_lamp;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::{ContainerClass, Surface, SvgClass, TextClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{space as gap, text as type_size};
use coroom_ui::widget::{self as ui, Kind};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, Row, Space, container, row, rule, scrollable};

use crate::ui::app::{App, Effect, Event, Message};
use crate::ui::stats;

mod doctor_labels;
mod lines;
mod metrics;
mod report;
mod route;
mod scrub;
pub(crate) mod shots;
mod stages;
mod state;
mod update;
mod view;

use doctor_labels::*;
use lines::*;
use metrics::*;
pub use report::*;
use route::*;
pub use scrub::*;
use stages::*;
pub use state::*;
pub use update::*;
pub use view::*;

#[cfg(test)]
mod tests;
