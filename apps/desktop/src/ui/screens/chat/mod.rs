use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use coroom_session::Permissions;
use coroom_session::input::capture::Allowed;
use coroom_session::remote::chat::validate_text;
use coroom_session::remote::{ChatLine, RoomMember, SessionEvent};
use coroom_transport::proto::control::CHAT_TEXT_MAX_CHARS;
use coroom_ui::editor::EditorClass;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::selectable::selectable;
use coroom_ui::style::{ButtonClass, ContainerClass, SvgClass, TextClass};
use coroom_ui::theme::{Mode, Palette, Tone};
use coroom_ui::tokens::{radius, size, space, text as type_size};
use coroom_ui::widget::{self as ui, Kind};
use coroom_ui::{Element, Renderer};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Color, ContentFit, Font, Length, Padding, Size, mouse};
use iced_widget::text::Span;
use iced_widget::text_editor::{self, Binding, KeyPress};
use iced_widget::{
    Column, Space, button, center, container, hover, mouse_area, rich_text, row, scrollable, span,
    stack, text,
};

use crate::ui::app::{App, Effect, Event, Message, Night, Page, Screen};
use crate::ui::avatars;
use crate::ui::notify;
use crate::ui::screens::guest::{self, Tab};
use crate::ui::settings::SoundEvent;

mod events;
mod links;
mod model;
mod pictures;
mod session;
pub(crate) mod shots;
mod state;
mod update;
mod view;

pub use events::*;
pub use links::*;
pub use model::*;
use pictures::*;
pub use pictures::{
    ChatImageId, ChatImageState, Large, Offered, Parcel, PictureJob, PictureMsg, Sight, Spot,
    advance, blurred, decode, due, in_sight, next_frame, play, prepare, thumb,
};
use session::*;
pub use state::*;
pub use update::*;
pub use view::*;

#[cfg(test)]
mod tests;
