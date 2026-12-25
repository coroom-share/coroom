use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::audio::AudioError;
use coroom_session::input::gamepad::PadChoice;
use coroom_session::remote::audio::DeviceSwitchError;
use coroom_session::remote::{GuestStatus, QualityLevel, SessionEvent};
use coroom_session::{GuestId, Permissions, SessionError};
use coroom_transport::api::ServerProbe;
use coroom_transport::proto::api::{Devices, Friends, Usage};
use coroom_transport::proto::signal::{Activity, OwnRoom};
use coroom_ui::theme::{Accent, Mode, Palette, Tone};
use coroom_ui::widget::{self as ui};
use coroom_ui::{Element, Theme, font::Fonts};
use iced_core::{Alignment, Length, Padding};
use iced_widget::{container, row};

use super::avatars;
use super::controllers;
use super::notify;
use super::readiness;
use super::screens::updates;
use super::screens::{
    account, chat, diagnostics, friends, guest, home, host, login, settings as settings_screen,
};
use super::settings::{ServerEntry, Settings, SoundEvent, ThemeChoice};
use super::system::SystemAppearance;
use super::video::VideoFeed;

#[cfg(test)]
use crate::update::ReportKind;
use crate::update::{Command, ProtocolGap, Release, Report, Updater};

mod frame;

mod flow;

mod reduce;

mod versions;

mod navigation;

mod shortcuts;

mod dispatch;

mod dispatch_later;

mod view;

mod header;

mod rail;

mod rail_footer;

mod dialog_view;

mod event;
pub use event::*;

mod message;
pub use message::*;

mod effect;
pub use effect::*;

mod state;
pub use state::*;

mod night;
pub(crate) use night::Night;
use night::*;

#[derive(Debug)]
pub struct App {
    pub settings: Settings,
    pub system: SystemAppearance,
    pub fonts: Fonts,
    pub theme: Theme,
    pub dark: Palette,
    pub screen: Screen,
    pub page: Page,
    pub page_change: Option<PageChange>,
    pub history: Vec<Page>,
    pub window: iced_core::Size,
    pub scale: f32,
    pub live_since: Option<Instant>,
    pub account: Option<AccountInfo>,
    pub friends: Load<Friends>,
    pub usage: Option<Usage>,
    pub invitations: Vec<Invitation>,
    pub own_rooms: Vec<OwnRoom>,
    pub login: login::State,
    pub home: home::State,
    pub friends_page: friends::State,
    pub host: host::State,
    pub guest: Option<guest::State>,
    pub settings_page: settings_screen::State,
    pub controllers: Option<controllers::Snapshot>,
    pub readiness: readiness::State,
    pub account_page: account::State,
    pub diagnostics: diagnostics::State,
    pub chat: chat::State,
    pub notify: notify::State,
    pub avatars: avatars::Store,
    pub server_status: ServerStatus,
    pub toasts: Vec<Toast>,
    next_toast: u64,
    settings_dirty: Option<Instant>,
    pub dialog: Option<Dialog>,
    pub account_menu: bool,
    pub fullscreen: bool,
    pub window_hidden: bool,
    pub now: Instant,
    pub ui_draws: super::pacing::DrawTimes,
    pub overlay_since: Option<Instant>,
    pub probe: bool,
    pub version: &'static str,
    pub update: UpdateState,
    pub video_support: Option<VideoSupport>,
    pub carried_mute: Option<bool>,
}

pub const PAGE_ID: &str = "page";

pub const RAIL_ID: &str = "rail";

pub const RAIL_MIC_ID: &str = "rail-mic";

pub const RAIL_ACCOUNT_ID: &str = "rail-account";

pub const HEADERBAR_HEIGHT: f32 = ui::RAIL_ITEM + 2.0 * coroom_ui::tokens::space::XS;

pub const SETTINGS_SAVE_DELAY: Duration = Duration::from_millis(600);

pub const JOIN_REQUEST_TTL: Duration = Duration::from_secs(60);

pub fn quality_tone(level: QualityLevel) -> Tone {
    match level {
        QualityLevel::Excellent | QualityLevel::Good => Tone::Success,
        QualityLevel::Acceptable => Tone::Warning,
        QualityLevel::Poor => Tone::Error,
    }
}

pub fn quality_label(level: QualityLevel) -> &'static str {
    match level {
        QualityLevel::Excellent => t!("host-quality-excellent"),
        QualityLevel::Good => t!("host-quality-good"),
        QualityLevel::Acceptable => t!("host-quality-fair"),
        QualityLevel::Poor => t!("host-quality-poor"),
    }
}

pub fn quality_description(level: QualityLevel) -> &'static str {
    match level {
        QualityLevel::Excellent => t!("quality-description-excellent"),
        QualityLevel::Good => t!("quality-description-good"),
        QualityLevel::Acceptable => t!("quality-description-fair"),
        QualityLevel::Poor => t!("quality-description-poor"),
    }
}

#[cfg(test)]
pub(crate) mod tests;
