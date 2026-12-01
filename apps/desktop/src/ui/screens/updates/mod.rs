use coroom_ui::Element;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::{ContainerClass, ProgressClass, SvgClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::space;
use coroom_ui::widget::{self as ui, Kind};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Row, container, progress_bar, row};

use crate::ui::app::{App, Effect, Message};
use crate::ui::screens::settings::ago_secs;
use crate::update::{Channel, HomeNotice, NoticeOnly, Progress, ProtocolGap, Stage};

mod banners;
mod buttons;
pub(crate) mod shots;
mod status;
mod update;

pub use banners::*;
use buttons::*;
pub use status::*;
pub use update::*;
