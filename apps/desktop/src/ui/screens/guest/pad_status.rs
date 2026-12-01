use super::*;

pub fn pad_status(app: &App, state: &State, now: Instant) -> Option<PadStatus> {
    let slot = state.stats.as_ref()?.allowed.gamepad_slot?;
    let link = &state.pad_link;
    let problem = |tone, problem, text: String| {
        Some(PadStatus {
            tone,
            text,
            problem: Some(problem),
        })
    };
    if link.error.is_some() {
        return problem(
            Tone::Error,
            PadProblem::Unreadable,
            t!("room-controller-without-read").to_owned(),
        );
    }
    let pads = state.pads.as_ref()?;
    let Some(active) = pads.iter().find(|pad| pad.active) else {
        return match (&app.settings.input.pad, pads.last()) {
            (PadChoice::Pad(key), _) if !pads.iter().any(|pad| &pad.key == key) => problem(
                Tone::Warning,
                PadProblem::ChosenMissing,
                t!("room-controller-chosen-missing", name = key.name),
            ),
            (_, Some(_))
                if pads
                    .iter()
                    .filter(|pad| pad.looks == PadLooks::Gamepad)
                    .count()
                    > 1 =>
            {
                problem(
                    Tone::Info,
                    PadProblem::Choose,
                    t!("room-controller-choose", count = pads.len()),
                )
            }
            (_, Some(other)) => problem(
                Tone::Warning,
                PadProblem::NotAPad,
                t!("room-controller-not-looks", name = other.key.name),
            ),
            (_, None) => problem(
                Tone::Warning,
                PadProblem::NoPad,
                t!("room-controller-none", slot = slot),
            ),
        };
    };
    let name = active.key.name.as_str();
    let host = state
        .host_name
        .clone()
        .unwrap_or_else(|| t!("room-controller-host").to_owned());
    if pad_paused(app) {
        return Some(PadStatus {
            tone: Tone::Neutral,
            text: t!("room-controller-pause-away", name = name),
            problem: None,
        });
    }
    let report = link.report.as_ref();
    match report.map(|report| &report.state) {
        Some(HostPadState::Failed(_)) => {
            return problem(
                Tone::Error,
                PadProblem::HostFailed,
                t!("room-controller-failure-host", name = name, host = host),
            );
        }
        Some(HostPadState::Paused) => {
            return problem(
                Tone::Warning,
                PadProblem::HostPaused,
                t!("room-controller-pause-host", name = name, host = host),
            );
        }
        Some(HostPadState::Ready) | None => {}
    }
    let Some(raw) = link.raw else {
        let late = state
            .pad_asked_at
            .is_some_and(|asked| now.saturating_duration_since(asked) >= PAD_ANSWER_WAIT);
        if late {
            return problem(
                Tone::Warning,
                PadProblem::NoAnswer,
                t!("room-controller-without-response", name = name, host = host),
            );
        }
        return Some(PadStatus {
            tone: Tone::Neutral,
            text: t!(
                "room-controller-waiting",
                name = name,
                slot = slot,
                host = host
            ),
            problem: None,
        });
    };
    let reason = report
        .and_then(|report| report.note)
        .or(match active.kind {
            PadKind::Converted(note) => Some(note),
            PadKind::Hid | PadKind::XInput => None,
        })
        .and_then(crate::remote::guest_pad_note);
    let mut text = match (raw, reason) {
        (true, _) => t!("room-controller-as-is-which", name = name, slot = slot),
        (false, Some(reason)) => t!(
            "room-controller-converted-because",
            name = name,
            slot = slot,
            reason = reason
        ),
        (false, None) => t!("room-controller-converted", name = name, slot = slot),
    };
    if active.looks == PadLooks::NotAPad {
        text.push(' ');
        text.push_str(t!("room-controller-odd"));
    }
    Some(PadStatus {
        tone: Tone::Neutral,
        text,
        problem: None,
    })
}
