use super::*;
use iced_widget::{column, row};

pub(super) fn hears_muted(room: &Room, id: GuestId) -> bool {
    room.muted.contains(&id)
}

pub(super) fn relay_reason(status: &GuestStatus) -> Option<&'static str> {
    let silent = !status.candidates.is_empty()
        && status
            .candidates
            .iter()
            .all(|candidate| matches!(candidate.outcome, CandidateOutcome::NoResponse));
    silent.then(|| t!("host-cgnat"))
}

pub(super) fn quality_label(level: QualityLevel) -> &'static str {
    match level {
        QualityLevel::Excellent => t!("host-quality-excellent"),
        QualityLevel::Good => t!("host-quality-good"),
        QualityLevel::Acceptable => t!("host-quality-fair"),
        QualityLevel::Poor => t!("host-quality-poor"),
    }
}

pub fn person_id(person: Person) -> iced_widget::Id {
    iced_widget::Id::from(match person {
        Person::Me => "person-me".to_owned(),
        Person::Guest(id) => format!("person-{}", id.0),
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum RowKey {
    Me,
    Guest(GuestId),
    Leaving(GuestId),
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum TrayKey {
    Request(u64),
    Leaving(u64, Instant),
}

pub(super) fn people_section<'a>(app: &'a App, room: &'a Room) -> Element<'a, Message> {
    let voice_rule = if room.guests_muted {
        t!("host-voice-join-muted")
    } else {
        t!("host-voice-join-talking")
    };
    let narrow = compact(app);
    let pause_button = |paused: bool, enabled: bool| -> Element<'a, Message> {
        if narrow {
            return if paused {
                ui::with_tooltip(
                    ui::button_with(
                        Kind::Normal,
                        t!("host-resume"),
                        Some(Icon::Play),
                        enabled.then(|| on(Msg::Pause(false))),
                    ),
                    t!("host-resume-keyboard-and-controllers"),
                )
            } else {
                ui::with_tooltip(
                    ui::button_with(
                        Kind::Normal,
                        t!("host-pause"),
                        Some(Icon::Pause),
                        enabled.then(|| on(Msg::Pause(true))),
                    ),
                    t!("host-pause-keyboard-and-controllers"),
                )
            };
        }
        if paused {
            ui::button_with(
                Kind::Normal,
                t!("host-resume-keyboard-and-controllers"),
                Some(Icon::Play),
                enabled.then(|| on(Msg::Pause(false))),
            )
            .into()
        } else {
            ui::button_with(
                Kind::Normal,
                t!("host-pause-keyboard-and-controllers"),
                Some(Icon::Pause),
                enabled.then(|| on(Msg::Pause(true))),
            )
            .into()
        }
    };
    let pause = ui::reserve(
        [pause_button(false, true), pause_button(true, true)],
        Some(pause_button(
            room.paused,
            room.paused || !room.guests.is_empty(),
        )),
    )
    .align_x(Horizontal::Right);
    let paused = || {
        ui::with_tooltip(
            ui::status_badge(Tone::Warning, t!("host-in-pause")),
            t!("host-in-pause-detail"),
        )
    };
    let head = row![
        ui::strong(t!("host-people", valor = room.guests.len() + 1)).size(GROUP_TITLE),
        ui::with_tooltip(
            icon_with(Icon::Info, size::ICON, SvgClass::Secondary),
            voice_rule
        ),
        ui::reserve(
            [ui::status_badge(Tone::Warning, t!("host-in-pause"))],
            room.paused.then(paused)
        ),
        ui::fill(),
        pause,
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    column![head, people_list(app, room)]
        .spacing(space::XXS)
        .into()
}
