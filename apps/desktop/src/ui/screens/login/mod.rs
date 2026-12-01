use std::time::Instant;

use coroom_transport::api::ServerProbe;
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_ui::Element;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::{ButtonClass, ContainerClass, SvgClass, TextClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{size, space};
use coroom_ui::widget::{self as ui, Kind};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, button, container, row, scrollable};

use crate::ui::app::{App, Effect, Event, Message, Page, Screen, host_of};
use crate::ui::settings::{ServerEntry, Settings};

mod checks;
mod events;
mod navigation;
mod state;
mod update;
mod view;

pub use checks::*;
pub use events::*;
pub use navigation::*;
pub use state::*;
pub use update::*;
pub use view::*;

#[cfg(test)]
mod tests;
