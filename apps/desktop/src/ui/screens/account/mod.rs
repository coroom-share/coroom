use std::time::{Instant, SystemTime, UNIX_EPOCH};

use coroom_ui::Element;
use coroom_ui::animate::Collapse;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::motion::{EXIT_EASING, Token};
use coroom_ui::style::{ButtonClass, ContainerClass, Surface, SvgClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{size, space, text as type_size};
use coroom_ui::widget::{self as ui, Kind};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, container, row};

use crate::ui::app::{AccountInfo, App, Effect, Load, Message};
use crate::ui::avatars;
use crate::ui::screens::settings;

pub(crate) mod shots;
mod state;
mod update;
mod view;

pub use state::*;
pub use update::*;
pub use view::*;

#[cfg(test)]
mod tests;
