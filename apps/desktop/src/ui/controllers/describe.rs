use std::time::{Duration, Instant};

use coroom_session::input::gamepad::{PadBus, PadChoice, PadKey, Rejection, SeenPad, SeenState};
use coroom_ui::theme::Tone;

use super::Snapshot;

pub const MOVING: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq)]
pub enum Seen {
    Looking,
    Unreadable,
    Nothing,
    Pads(Vec<Line>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: String,
    pub detail: String,
    pub tone: Tone,
    pub offer: Option<PadKey>,
}

pub fn describe(snapshot: Option<&Snapshot>, choice: &PadChoice, now: Instant) -> Seen {
    let Some(snapshot) = snapshot else {
        return Seen::Looking;
    };
    if snapshot.unreadable {
        return Seen::Unreadable;
    }
    let lines: Vec<Line> = snapshot
        .seen
        .iter()
        .filter(|pad| pad.state != SeenState::Rejected(Rejection::ReadOverHid))
        .map(|pad| line(pad, choice, now))
        .collect();
    if lines.is_empty() {
        Seen::Nothing
    } else {
        Seen::Pads(lines)
    }
}

fn line(pad: &SeenPad, choice: &PadChoice, now: Instant) -> Line {
    let chosen = matches!(choice, PadChoice::Pad(key) if *key == pad.key);
    let (tone, state, offer) = match pad.state {
        SeenState::Active => (Tone::Success, t!("controllers-sending"), false),
        SeenState::Ready => (Tone::Info, t!("controllers-ready"), !chosen),
        SeenState::Rejected(rejection) => {
            let offer = matches!(rejection, Rejection::NeedsChoice | Rejection::NotAPad);
            (tone_of(rejection), said(rejection), offer && !chosen)
        }
    };
    let bus = match pad.bus {
        PadBus::Usb => Some(t!("controllers-usb")),
        PadBus::Bluetooth => Some(t!("controllers-bluetooth")),
        PadBus::Unknown => None,
    };
    let moving = pad
        .last_input
        .is_some_and(|at| now.saturating_duration_since(at) < MOVING);
    let parts: Vec<&str> = bus
        .into_iter()
        .chain([state])
        .chain(moving.then(|| t!("controllers-moving")))
        .collect();
    Line {
        name: pad.key.name.clone(),
        detail: parts.join(" · "),
        tone,
        offer: offer.then(|| pad.key.clone()),
    }
}

fn tone_of(rejection: Rejection) -> Tone {
    match rejection {
        Rejection::CannotOpen | Rejection::NoRawCollection => Tone::Error,
        _ => Tone::Warning,
    }
}

fn said(rejection: Rejection) -> &'static str {
    match rejection {
        Rejection::NotAPad => t!("controllers-state-not-a-pad"),
        Rejection::NeedsChoice => t!("controllers-state-needs-choice"),
        Rejection::ReadOverHid | Rejection::NotListed => t!("controllers-state-not-listed"),
        Rejection::Virtual => t!("controllers-state-virtual"),
        Rejection::NoRawCollection => t!("controllers-state-unreadable"),
        Rejection::CannotOpen => t!("controllers-state-cannot-open"),
    }
}
