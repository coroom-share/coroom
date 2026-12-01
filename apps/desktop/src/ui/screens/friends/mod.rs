use std::time::Instant;

use coroom_transport::proto::api::{Friend, Friends};
use coroom_transport::proto::signal::Activity;
use coroom_ui::Element;
use coroom_ui::animate::Collapse;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::motion::{EXIT_EASING, Token};
use coroom_ui::style::{Surface, SvgClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{size, space};
use coroom_ui::widget::{self as ui, Kind};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, container, row};

use crate::ui::app::{App, Dialog, Effect, Load, Message};
use crate::ui::avatars;
use crate::ui::screens::home::{self, Msg as HomeMsg};

mod groups;
pub(crate) mod shots;
mod state;
mod update;
mod view;

pub use groups::*;
pub use state::*;
pub use update::*;
pub use view::*;
