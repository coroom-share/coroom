use super::*;
use iced_widget::{column, row};

pub(super) fn pad_line<'a>(app: &'a App, status: &'a GuestStatus) -> Element<'a, Message> {
    let id = status.guest;
    let max = coroom_session::input::max_gamepads();
    let slots = pad_choices(app.settings.input.preferred_slot, max);
    let current = PadSlot(status.permissions.gamepad_slot);
    let (name, note, badge) = match &status.gamepad {
        None => (
            t!("host-yet-not-has-connected-no-controller").to_owned(),
            None,
            None,
        ),
        Some(pad) => {
            let transport = match pad.transport {
                PadTransport::Hid => "HID",
                PadTransport::XInput => "XInput",
                PadTransport::Converted => t!("host-only-converted"),
            };
            (
                match (status.gamepad_problem.is_some(), pad.raw) {
                    (true, _) => t!("host-their-controller-name", name = pad.name.as_str()),
                    (false, true) => t!(
                        "host-their-controller-as-is-which",
                        name = pad.name.as_str()
                    ),
                    (false, false) => {
                        t!("host-their-controller-converted", name = pad.name.as_str())
                    }
                },
                pad.note
                    .and_then(crate::remote::host_pad_note)
                    .map(|note| t!("host-goes-converted-note", note = note)),
                Some(format!(
                    "{:04x}:{:04x} · {transport}",
                    pad.vendor, pad.product
                )),
            )
        }
    };
    let pad_badge = |label: String| ui::status_badge(Tone::Neutral, label);
    let texts = column![
        row![
            ui::body(t!("host-controller")),
            ui::reserve(
                [pad_badge("8888:8888 · XInput".to_owned())],
                badge.map(pad_badge)
            ),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
        ui::one_line(name, ui::caption).width(Length::Fill),
        ui::reserve(
            [ui::caption(" ").into()],
            note.map(|note| ui::one_line(note, ui::caption).width(Length::Fill).into()),
        ),
    ]
    .spacing(2)
    .width(Length::Fill);
    let selects = row![
        ui::select(slots, Some(current), move |slot| on(Msg::Pad(id, slot))),
        ui::select(
            vec![PadMode(true), PadMode(false)],
            Some(PadMode(status.permissions.gamepad_raw)),
            move |mode| on(Msg::PadMode(id, mode)),
        ),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    let line: Element<'a, Message> = if compact(app) {
        column![texts, row![ui::fill(), selects]]
            .spacing(space::XS)
            .into()
    } else {
        row![texts, selects]
            .spacing(space::S)
            .align_y(Alignment::Center)
            .into()
    };
    let Some(problem) = &status.gamepad_problem else {
        return line;
    };
    column![
        line,
        ui::banner(
            Tone::Error,
            t!(
                "host-controller-without-create",
                name = status.name.as_str(),
                problem = problem.as_str()
            ),
            Some((t!("host-copy-reason"), Message::Copy(problem.clone()))),
        ),
    ]
    .spacing(space::XS)
    .into()
}
