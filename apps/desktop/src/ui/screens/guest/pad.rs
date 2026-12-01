use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PadLink {
    pub raw: Option<bool>,
    pub report: Option<PadReport>,
    pub error: Option<String>,
    pub pressed: (u64, Option<PadKey>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadProblem {
    Unreadable,
    NoPad,
    ChosenMissing,
    NotAPad,
    Choose,
    NoAnswer,
    HostFailed,
    HostPaused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadStatus {
    pub tone: Tone,
    pub text: String,
    pub problem: Option<PadProblem>,
}

pub fn picker_visible(app: &App, state: &State) -> bool {
    let has_slot = state
        .stats
        .as_ref()
        .is_some_and(|stats| stats.allowed.gamepad_slot.is_some());
    let Some(pads) = state.pads.as_ref() else {
        return false;
    };
    if !has_slot || pad_paused(app) || state.pad_link.error.is_some() || pads.is_empty() {
        return false;
    }
    state.pad_picker_open || (!state.pad_picker_dismissed && !pads.iter().any(|pad| pad.active))
}

pub fn picker_choice(app: &App, state: &State) -> Option<PadKey> {
    let pads = state.pads.as_ref()?;
    let connected = |key: &PadKey| pads.iter().any(|pad| &pad.key == key);
    state
        .pad_pick
        .clone()
        .filter(|key| connected(key))
        .or_else(|| {
            pads.iter()
                .find(|pad| pad.active)
                .map(|pad| pad.key.clone())
        })
        .or_else(|| match &app.settings.input.pad {
            PadChoice::Pad(key) if connected(key) => Some(key.clone()),
            _ => None,
        })
        .or_else(|| {
            pads.iter()
                .find(|pad| pad.looks == PadLooks::Gamepad)
                .or(pads.first())
                .map(|pad| pad.key.clone())
        })
}

pub fn pad_problem_short(problem: PadProblem, slot: u8) -> String {
    match problem {
        PadProblem::Unreadable => t!("room-controller-short-without-read").to_owned(),
        PadProblem::NoPad => t!("room-controller-short-none", slot = slot),
        PadProblem::ChosenMissing => t!("room-controller-short-chosen-missing").to_owned(),
        PadProblem::NotAPad => t!("room-controller-short-not-looks").to_owned(),
        PadProblem::Choose => t!("room-controller-short-choose").to_owned(),
        PadProblem::NoAnswer => t!("room-controller-short-without-response").to_owned(),
        PadProblem::HostFailed => t!("room-controller-short-failure-host").to_owned(),
        PadProblem::HostPaused => t!("room-controller-short-pause-host").to_owned(),
    }
}

pub(super) fn pads_notice(
    before: &[ConnectedPad],
    after: &[ConnectedPad],
    slot: bool,
) -> Option<String> {
    let has = |list: &[ConnectedPad], key: &PadKey| list.iter().any(|pad| &pad.key == key);
    let active = after
        .iter()
        .find(|pad| pad.active)
        .map(|pad| pad.key.name.as_str());
    let (mut text, connected) = if let Some(pad) = after.iter().find(|p| !has(before, &p.key)) {
        (
            t!("room-controller-connected", name = pad.key.name.as_str()),
            Some(&pad.key),
        )
    } else {
        let pad = before.iter().find(|p| !has(after, &p.key))?;
        (
            t!("room-controller-disconnected", name = pad.key.name.as_str()),
            None,
        )
    };
    if slot {
        let more = match (active, connected) {
            (Some(name), Some(key)) if name != key.name => {
                t!("room-you-still-sending", name = name)
            }
            (Some(name), None) => t!("room-now-you-send", name = name),
            (None, None) => t!("room-not-you-send-no-controller").to_owned(),
            _ => String::new(),
        };
        if !more.is_empty() {
            text.push(' ');
            text.push_str(&more);
        }
    }
    Some(text)
}

pub fn permissions_notice(before: Allowed, after: Allowed) -> Option<(Tone, String)> {
    if before == after {
        return None;
    }
    let gained = |b: bool, a: bool| !b && a;
    let text = if gained(before.keyboard_mouse, after.keyboard_mouse) {
        (
            Tone::Success,
            t!("room-host-you-has-given-keyboard").to_owned(),
        )
    } else if before.keyboard_mouse && !after.keyboard_mouse {
        (Tone::Warning, t!("room-host-you-has-removed").to_owned())
    } else if let (None, Some(slot)) = (before.gamepad_slot, after.gamepad_slot) {
        (Tone::Success, t!("room-host-you-has-given", slot = slot))
    } else if after.gamepad_slot.is_none() {
        (Tone::Warning, t!("room-host-you-has-removed-2").to_owned())
    } else {
        (
            Tone::Info,
            t!(
                "room-now-you-can",
                label = crate::ui::grants::allowed(&after, false)
            ),
        )
    };
    Some(text)
}
