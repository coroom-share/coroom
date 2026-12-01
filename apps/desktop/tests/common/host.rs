#![allow(dead_code, unused_imports)]

use std::time::Instant;

pub use coroom_desktop::ui::app::{
    AccountInfo, App, Dialog, Effect, Event, HostRequest, HostVoice, Load, Message, Page, Screen,
};
pub use coroom_desktop::ui::screens::host::*;
pub use coroom_desktop::ui::settings::{MAX_VOICE_VOLUME, RememberedApp, ServerEntry, Settings};
pub use coroom_desktop::ui::system::SystemAppearance;
pub use coroom_desktop::ui::video::VideoFeed;
pub use coroom_session::audio::GameCapture;
pub use coroom_session::audio::apps::{AppFilter, PlayingApp};
pub use coroom_session::capture::{CaptureTarget, ShareChoice, ShareKind};
pub use coroom_session::remote::{GuestStatus, SessionEvent};
pub use coroom_session::{GuestId, Permissions};
pub use coroom_transport::proto::api::{Friend, Friends};
pub use coroom_ui::font::Fonts;
pub use coroom_ui::theme::Tone;

pub fn app() -> App {
    App::new(
        Settings::default(),
        SystemAppearance::default(),
        Fonts::default(),
        Instant::now(),
    )
}

pub fn account() -> AccountInfo {
    AccountInfo {
        server: ServerEntry {
            url: "https://coroom.example.com".to_owned(),
            fingerprint: None,
            tcp_port: None,
            username: None,
        },
        username: "ana".into(),
        display_name: "Ana".into(),
        user_id: 1,
        device: "pc".into(),
        fingerprint: String::new(),
        avatar: None,
    }
}

pub fn status(id: u32, name: &str) -> GuestStatus {
    GuestStatus {
        guest: GuestId(id),
        user: u64::from(id) + 10,
        avatar: None,
        name: name.into(),
        public_key: [0; 32],
        fingerprint: "ab".repeat(32),
        safety_number: coroom_transport::crypto::SafetyNumber::between(&[1; 32], &[2; 32]),
        permissions: Permissions::VIEW_ONLY,
        leaf: id,
        path: None,
        remote: None,
        rtt_ms: None,
        target_kbps: None,
        link_kbps: None,
        candidates: Vec::new(),
        input_key: true,
        input: Default::default(),
        gamepad: None,
        gamepad_problem: None,
        can_host: true,
        device: None,
        video_paused: false,
    }
}

pub fn open_room(app: &mut App) {
    app.update(Message::Host(Msg::Start));
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "K7Q2MZ".into(),
        fingerprint: "cd".repeat(32),
    })));
    app.update(Message::Event(Event::HostGuests(
        vec![status(1, "Bea"), status(2, "Carla")],
        HostVoice::default(),
    )));
}

pub fn playing(keys: &[&str]) -> Vec<PlayingApp> {
    keys.iter()
        .map(|key| PlayingApp::new(key, key.trim_end_matches(".exe"), Vec::new()))
        .collect()
}

pub fn window(id: u64, title: &str, app: Option<&str>) -> CaptureTarget {
    CaptureTarget::Window {
        id,
        title: title.into(),
        app: app.map(str::to_owned),
    }
}

pub fn friend(id: u64, name: &str, online: bool) -> Friend {
    Friend {
        id,
        username: name.to_lowercase(),
        display_name: name.to_owned(),
        online,
        activity: Default::default(),
        avatar: None,
    }
}
