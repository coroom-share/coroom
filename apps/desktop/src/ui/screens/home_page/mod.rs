use std::collections::HashMap;
use std::time::{Duration, Instant};

use coroom_transport::proto::api::{Friend, Friends};
use coroom_transport::proto::signal::{Activity, OwnRoom, ROOM_CODE_LEN, is_valid_room_code};
use coroom_ui::Element;
use coroom_ui::animate::{Collapse, Shift};
use coroom_ui::font::SEMIBOLD;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::motion::{EXIT_EASING, Token};
use coroom_ui::style::{ButtonClass, ContainerClass, InputClass, Surface, SvgClass, TextClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{seat, size, space, text as type_size};
use coroom_ui::widget::{self as ui, CodeSize, Kind};
use iced_core::text::{LineHeight, Wrapping};
use iced_core::{Alignment, Length, Padding};
use iced_widget::{Column, Row, Space, container, row, text, text_input};

use crate::ui::app::{
    App, Effect, Event, Invitation, JOIN_REQUEST_TTL, Load, Message, Page, Screen,
};
use crate::ui::avatars;
use crate::ui::readiness;
use crate::ui::screens::friends::{self, Msg as FriendsMsg};
use crate::ui::screens::guest;
use crate::ui::stats;
use coroom_session::readiness as checks;

pub mod joining;
mod presence;
pub(crate) mod shots;
mod state;
mod tick;
mod update;
mod view;

pub use presence::*;
pub use state::*;
pub use tick::*;
pub use update::*;
pub use view::*;

#[cfg(test)]
mod tests;
