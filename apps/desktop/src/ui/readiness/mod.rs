use std::time::{Duration, Instant};

use coroom_session::readiness::{
    Check, CheckState, Failure, Fix, Readiness, RemoteControlError, Side,
};

use crate::ui::app::{App, Effect, Message, Page};
use crate::ui::screens::settings::{self, SettingsPage};

pub(crate) mod shots;
mod texts;
mod view;

pub use texts::{failure_text, label};
pub use view::{page, pending_line};

pub const COPIED_FOR: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Default)]
pub struct State {
    pub readiness: Readiness,
    pub copied_at: Option<Instant>,
    pub marked: Option<Check>,
    pub running: bool,
}

impl State {
    pub fn status(&self, check: Check) -> CheckState {
        self.readiness
            .state(check)
            .cloned()
            .unwrap_or(CheckState::Checking)
    }

    pub fn pending(&self, side: Side) -> bool {
        self.readiness.first_failed(side).is_some()
    }

    pub fn copied(&self, now: Instant) -> bool {
        self.copied_at
            .is_some_and(|at| now.saturating_duration_since(at) < COPIED_FOR)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Results(Readiness),
    CheckAgain,
    Act(Fix),
    Allowed(Result<Option<String>, RemoteControlError>),
    CopyReport,
    OpenLogFolder,
    Open(Side),
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Results(results) => {
            let state = &mut app.readiness;
            state.running = false;
            for (check, status) in results.states {
                state.readiness.set(check, status);
            }
            if state
                .marked
                .is_some_and(|check| !state.status(check).is_failed())
            {
                state.marked = None;
            }
            Vec::new()
        }
        Msg::CheckAgain => {
            app.readiness.marked = None;
            refresh(app)
        }
        Msg::Act(Fix::Allow) => {
            let state = &mut app.readiness;
            state
                .readiness
                .set(Check::RemoteControl, CheckState::Checking);
            vec![Effect::AllowRemoteControl]
        }
        Msg::Act(Fix::ChooseDevice) => open_settings(app, SettingsPage::Audio),
        Msg::Act(Fix::ChooseController) => open_settings(app, SettingsPage::Gamepads),
        Msg::Allowed(answer) => allowed(app, answer),
        Msg::CopyReport => {
            app.readiness.copied_at = Some(app.now);
            vec![Effect::Copy(crate::ui::screens::diagnostics::report(app))]
        }
        Msg::OpenLogFolder => vec![Effect::OpenFolder(
            crate::logging::log_dir().display().to_string(),
        )],
        Msg::Open(side) => {
            app.readiness.marked = app.readiness.readiness.first_failed(side);
            open_settings(app, SettingsPage::Help)
        }
    }
}

pub fn refresh(app: &mut App) -> Vec<Effect> {
    let state = &mut app.readiness;
    if state.running {
        return Vec::new();
    }
    state.running = true;
    let in_room = app.host.is_open() || app.guest.is_some();
    let checks: Vec<Check> = Check::HOST
        .iter()
        .chain(Check::GUEST.iter())
        .copied()
        .filter(|check| !(in_room && *check == Check::ControllerChosen))
        .collect();
    for check in &checks {
        state.readiness.set(*check, CheckState::Checking);
    }
    vec![Effect::CheckReadiness {
        checks,
        microphone: app.settings.audio.microphone.clone(),
        output: app.settings.audio.speaker.clone(),
        chosen: app.settings.input.pad.clone(),
        saved: app.host.restore_tokens.input().is_some(),
        pads: !in_room,
    }]
}

fn allowed(app: &mut App, answer: Result<Option<String>, RemoteControlError>) -> Vec<Effect> {
    match answer {
        Ok(token) => {
            let mut effects = Vec::new();
            if let Some(token) = token {
                app.host.restore_tokens.set_input(Some(token));
                effects.push(Effect::SaveRestoreTokens(app.host.restore_tokens.clone()));
            }
            app.readiness.running = false;
            effects.extend(refresh(app));
            effects
        }
        Err(err) => {
            tracing::info!(error = %err, "remote control not allowed");
            let failure = match err {
                RemoteControlError::Refused => Failure::RemoteControlRefused,
                RemoteControlError::Unavailable(_) => Failure::RemoteControlUnavailable,
            };
            let state = &mut app.readiness;
            state
                .readiness
                .set(Check::RemoteControl, CheckState::Failed(failure));
            Vec::new()
        }
    }
}

pub fn row_id(check: Check) -> iced_core::widget::Id {
    match check {
        Check::GuestAudio => {
            settings::row_id(&format!("{} {}", t!("readiness-join"), label(check)))
        }
        _ => settings::row_id(label(check)),
    }
}

fn open_settings(app: &mut App, page: SettingsPage) -> Vec<Effect> {
    let mut effects = app.update(Message::Navigate(Page::Settings));
    effects.extend(settings::update(app, settings::Msg::Page(page)));
    effects
}

#[cfg(test)]
mod tests;
