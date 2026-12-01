use coroom_session::latency::InputLatency;
use coroom_session::remote::{
    CandidateClass, CandidateOutcome, CandidateReport, GuestPad, GuestStatus, PadTransport,
    SessionEvent,
};
use coroom_session::{GuestId, Permissions};
use coroom_transport::quic::Path;

use std::time::Duration;

use super::{
    HostAlert, Msg, Person, ShareMode, ShareOptions, SourceChoice, TargetOption, offer_handoff,
    settle,
};
use crate::ui::app::{App, Dialog, Event, HostVoice, Message, Page};
use crate::ui::settings::QualityPreset;
use crate::ui::shots::{Builder, NARROW, WIDE, game_frame, playing, safety, signed_in};
use crate::ui::video::VideoFeed;

fn monitors(app: &mut App) {
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: vec![coroom_session::capture::CaptureTarget::Monitor {
            id: 1,
            name: format!(
                "{} · 2560 × 1440",
                crate::ui::shots::sample("Main display", "Monitor principal")
            ),
        }],
        targets_error: None,
        apps: Ok(playing(&[
            ("juego.exe", crate::ui::shots::sample("Game", "Juego")),
            ("orbit.exe", "Orbit Browser"),
            ("wavelet.exe", "Wavelet Voice"),
        ])),
    })));
}

fn windows(app: &mut App) {
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::App,
        targets: vec![
            coroom_session::capture::CaptureTarget::Window {
                id: 7,
                title: crate::ui::shots::sample("Game", "Juego").to_owned(),
                app: Some("juego.exe".to_owned()),
            },
            coroom_session::capture::CaptureTarget::Window {
                id: 8,
                title: "Orbit Browser".to_owned(),
                app: Some("firefox.exe".to_owned()),
            },
        ],
        targets_error: None,
        apps: Ok(playing(&[
            ("juego.exe", crate::ui::shots::sample("Game", "Juego")),
            ("orbit.exe", "Orbit Browser"),
            ("wavelet.exe", "Wavelet Voice"),
        ])),
    })));
}

pub(crate) fn host_setup(app: &mut App) {
    signed_in(app, Page::Host);
    app.update(Message::Event(Event::Activity {
        user: 3,
        activity: coroom_transport::proto::signal::Activity::Playing,
    }));
    app.settings.audio.excluded_apps = vec![crate::ui::settings::RememberedApp {
        key: "discord.exe".to_owned(),
        name: "Wavelet Voice".to_owned(),
    }];
    monitors(app);
    app.update(Message::Host(Msg::Mark(2, true)));
    app.toasts.clear();
}

pub(crate) fn host_setup_window(app: &mut App) {
    signed_in(app, Page::Host);
    app.update(Message::Host(Msg::Mode(ShareMode::Window)));
    windows(app);
    app.update(Message::Host(Msg::Mark(2, true)));
    app.update(Message::Host(Msg::Mark(3, true)));
    app.toasts.clear();
}

pub(crate) fn host_setup_advanced(app: &mut App) {
    signed_in(app, Page::Host);
    app.update(Message::Host(Msg::Mode(ShareMode::Window)));
    windows(app);
    app.update(Message::Host(Msg::Preset(QualityPreset::MinLatency)));
    app.update(Message::Host(Msg::Fps(120)));
    app.update(Message::Host(Msg::Advanced(true)));
    settle(app);
    app.toasts.clear();
}

pub(crate) fn host_setup_wayland(app: &mut App) {
    signed_in(app, Page::Host);
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(playing(&[
            ("juego", crate::ui::shots::sample("Game", "Juego")),
            ("orbit", "Orbit Browser"),
            ("wavelet", "Wavelet Voice"),
        ])),
    })));
    app.update(Message::Event(Event::SharePicked(
        SourceChoice::Screen,
        Ok(Some(coroom_session::capture::PickedShare {
            target: coroom_session::capture::CaptureTarget::Monitor {
                id: 0,
                name: "2560 × 1440".to_owned(),
            },
            restore_token: None,
        })),
    )));
    app.toasts.clear();
}

mod builders;
mod guests;
mod scenes;

pub(crate) use builders::*;
pub(crate) use guests::*;
pub(crate) use scenes::*;
