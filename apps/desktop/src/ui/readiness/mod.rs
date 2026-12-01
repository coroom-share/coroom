use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::ui::app::{App, Effect, Message, Page};
use crate::ui::screens::settings::{self, SettingsPage};

pub(crate) mod shots;
mod view;

pub use view::{page, pending_line};

pub const COPIED_FOR: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Check {
    RemoteControl,
    Capture,
    Encoder,
    VirtualPads,
    ShareAudio,
    Controller,
    PadsRead,
    Decoder,
    JoinAudio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Share,
    Join,
}

impl Section {
    pub fn checks(self) -> &'static [Check] {
        match self {
            Section::Share => &[
                Check::RemoteControl,
                Check::Capture,
                Check::Encoder,
                Check::VirtualPads,
                Check::ShareAudio,
            ],
            Section::Join => &[
                Check::Controller,
                Check::PadsRead,
                Check::Decoder,
                Check::JoinAudio,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    NotAllowed,
    Capture,
    Encoder,
    VirtualPads,
    Headphones,
    Microphone,
    NoController,
    PadsUnreadable,
    Decoder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Allow,
    ChooseAudio,
}

impl Failure {
    pub fn action(self) -> Option<Action> {
        match self {
            Failure::NotAllowed => Some(Action::Allow),
            Failure::Headphones | Failure::Microphone => Some(Action::ChooseAudio),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Running,
    Ready(Option<String>),
    Failed(Failure),
}

#[derive(Debug, Clone, Default)]
pub struct State {
    pub statuses: HashMap<Check, Status>,
    pub copied_at: Option<Instant>,
    pub marked: Option<Check>,
}

impl State {
    pub fn status(&self, check: Check) -> Status {
        self.statuses
            .get(&check)
            .cloned()
            .unwrap_or(Status::Running)
    }

    pub fn first_failure(&self, section: Section) -> Option<Check> {
        section
            .checks()
            .iter()
            .copied()
            .find(|check| matches!(self.status(*check), Status::Failed(_)))
    }

    pub fn pending(&self, section: Section) -> bool {
        self.first_failure(section).is_some()
    }

    pub fn copied(&self, now: Instant) -> bool {
        self.copied_at
            .is_some_and(|at| now.saturating_duration_since(at) < COPIED_FOR)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Results(Vec<(Check, Status)>),
    CheckAgain,
    Act(Action),
    CopyReport,
    OpenLogFolder,
    Open(Section),
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Results(results) => {
            app.readiness.statuses.extend(results);
            let state = &mut app.readiness;
            if state
                .marked
                .is_some_and(|check| !matches!(state.status(check), Status::Failed(_)))
            {
                state.marked = None;
            }
            Vec::new()
        }
        Msg::CheckAgain => {
            app.readiness.statuses.clear();
            app.readiness.marked = None;
            Vec::new()
        }
        Msg::Act(Action::Allow) => Vec::new(),
        Msg::Act(Action::ChooseAudio) => open_settings(app, SettingsPage::Audio),
        Msg::CopyReport => {
            app.readiness.copied_at = Some(app.now);
            vec![Effect::Copy(crate::ui::screens::diagnostics::report(app))]
        }
        Msg::OpenLogFolder => vec![Effect::OpenFolder(
            crate::logging::log_dir().display().to_string(),
        )],
        Msg::Open(section) => {
            app.readiness.marked = app.readiness.first_failure(section);
            open_settings(app, SettingsPage::Help)
        }
    }
}

pub fn row_id(check: Check) -> iced_core::widget::Id {
    match check {
        Check::JoinAudio => {
            settings::row_id(&format!("{} {}", t!("readiness-join"), view::label(check)))
        }
        _ => settings::row_id(view::label(check)),
    }
}

fn open_settings(app: &mut App, page: SettingsPage) -> Vec<Effect> {
    let mut effects = app.update(Message::Navigate(Page::Settings));
    effects.extend(settings::update(app, settings::Msg::Page(page)));
    effects
}

#[cfg(test)]
mod tests;
