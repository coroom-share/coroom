use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_render::wgpu::{GpuContext, create_instance};
use coroom_render::{CursorImage, CursorOverlay, PresentFrame, PresentImage};
use coroom_transport::api::ServerProbe;
use coroom_transport::crypto::SafetyNumber;
use coroom_transport::proto::api::{Friend, FriendRequest, Friends, Usage};
use coroom_ui::font::Fonts;
use coroom_ui::theme::Mode;
use iced_core::widget::operation::{self, Operation};
use iced_core::{Event as UiEvent, Font, Pixels, Size, mouse, renderer, window};
use iced_runtime::user_interface::{self, UserInterface};
use iced_wgpu::graphics::{Shell, Viewport};
use iced_wgpu::{Engine, Renderer, wgpu};

use super::app::{AccountInfo, App, Event, Message, Page, Screen};
use super::screens::login::{self, Probe, Step};
use super::screens::{account, chat, diagnostics, friends, guest, home, host, settings};
use super::settings::{KnownPeer, ServerEntry, Settings, ThemeChoice};
use super::system::SystemAppearance;

mod shot_renderer;
pub use shot_renderer::*;

mod focus;
pub use focus::*;

mod samples;
pub(crate) use samples::*;

mod frames;
pub use frames::*;

mod base;
pub(crate) use base::*;

pub const SIZE: (u32, u32) = (1180, 780);

pub const SERVER: &str = "https://coroom.example.com";

pub struct Scene {
    pub name: String,
    pub app: App,
    pub scroll: f32,
}

pub fn scenes() -> Vec<Scene> {
    scenes_where(|_| true)
}

pub fn scene(name: &str) -> Option<Scene> {
    scenes_where(|full| full == name).pop()
}

fn scenes_where(wanted: impl Fn(&str) -> bool) -> Vec<Scene> {
    scenes_of(builders(), wanted)
}

fn scenes_of(builders: Vec<(&'static str, Builder)>, wanted: impl Fn(&str) -> bool) -> Vec<Scene> {
    let fonts = Fonts::detect(Some("Inter 11"));
    let mut scenes = Vec::new();
    for (mode, suffix) in [(Mode::Light, "light"), (Mode::Dark, "dark")] {
        for &(name, build) in &builders {
            if !wanted(&format!("{name}-{suffix}")) {
                continue;
            }
            let mut app = base(mode, fonts);
            build(&mut app);
            guest::shots::known_host(&mut app);
            app.page_change = None;
            app.refresh_theme();
            scenes.push(Scene {
                name: format!("{name}-{suffix}"),
                app,
                scroll: host::shots::scroll_of(name),
            });
        }
    }
    scenes
}

pub(crate) type Builder = fn(&mut App);

const LOGIN_BUILDERS: &[(&str, Builder)] = &[
    ("01-servers", servers),
    ("01-servers-switch", |app| {
        home::shots::home(app);
        app.update(Message::SwitchServer);
    }),
    ("02-new-server", new_server),
    ("02-server-other-version", |app| {
        new_server(app);
        if let Probe::Done { probe, .. } = &mut app.login.probe {
            probe.protocol = coroom_transport::proto::PROTOCOL_VERSION + 1;
        }
    }),
    ("03-sign-in", sign_in),
    ("04-create-account", create_account),
    ("04-restoring-no-answer", |app| {
        servers(app);
        app.login.restoring = true;
        app.login.waiting_since = app.now - Duration::from_secs(6);
    }),
    ("04-signing-in-no-answer", |app| {
        sign_in(app);
        app.login.busy = true;
        app.login.waiting_since = app.now - Duration::from_millis(4_600);
    }),
];

pub const NARROW: (u32, u32) = (900, 780);

pub const WIDE: (u32, u32) = (1366, 780);

const RAIL_BUILDERS: &[(&str, Builder)] = &[
    ("09-rail-wide-home", |app| {
        host::shots::host_room_join_request(app);
        app.window = iced_core::Size::new(WIDE.0 as f32, WIDE.1 as f32);
        app.update(Message::Navigate(Page::Home));
    }),
    ("09-rail-wide-room", |app| {
        host::shots::host_room_join_request(app);
        app.window = iced_core::Size::new(WIDE.0 as f32, WIDE.1 as f32);
    }),
    ("09-rail-narrow-friends", |app| {
        host::shots::host_room_join_request(app);
        app.window = iced_core::Size::new(NARROW.0 as f32, NARROW.1 as f32);
        app.update(Message::Navigate(Page::Friends));
    }),
];

pub(crate) type Unit = (&'static str, &'static [(&'static str, Builder)]);

pub const UNITS: [&str; 12] = [
    "login",
    "home",
    "friends",
    "account",
    "host",
    "guest",
    "settings",
    "diagnostics",
    "rail",
    "controllers",
    "readiness",
    "chat",
];

fn units() -> [Unit; 12] {
    [
        (UNITS[0], LOGIN_BUILDERS),
        (UNITS[1], home::shots::BUILDERS),
        (UNITS[2], friends::shots::BUILDERS),
        (UNITS[3], account::shots::BUILDERS),
        (UNITS[4], host::shots::BUILDERS),
        (UNITS[5], guest::shots::BUILDERS),
        (UNITS[6], settings::shots::BUILDERS),
        (UNITS[7], diagnostics::shots::BUILDERS),
        (UNITS[8], RAIL_BUILDERS),
        (UNITS[9], super::controllers::shots::BUILDERS),
        (UNITS[10], super::readiness::shots::BUILDERS),
        (UNITS[11], chat::shots::BUILDERS),
    ]
}

fn builders() -> Vec<(&'static str, Builder)> {
    units()
        .into_iter()
        .flat_map(|(_, builders)| builders.iter().copied())
        .collect()
}

pub fn unit_scenes(unit: &str) -> Option<Vec<Scene>> {
    let (_, builders) = units().into_iter().find(|(name, _)| *name == unit)?;
    Some(scenes_of(builders.to_vec(), |_| true))
}
