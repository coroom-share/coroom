use super::*;
use iced_widget::{column, row};

pub(super) fn guest_details<'a>(
    app: &'a App,
    room: &'a Room,
    status: &'a GuestStatus,
) -> Element<'a, Message> {
    let id = status.guest;
    let permissions = status.permissions;
    let muted = hears_muted(room, id);
    let volume = detail_row(
        t!("host-volume"),
        t!("host-volume-help"),
        volume_slider(
            volume_width(app),
            room.volume(id),
            muted,
            (Icon::Volume, Icon::VolumeOff),
            (
                if muted {
                    t!("host-return-a-hear", name = status.name.as_str())
                } else {
                    t!("host-stop-hear", name = status.name.as_str())
                },
                on(Msg::Hear(id, muted)),
            ),
            move |value| on(Msg::Volume(id, value)),
            on(Msg::VolumeDone(id)),
        ),
    );
    let keyboard = detail_row(
        t!("host-keyboard-and-mouse"),
        t!("host-keyboard-and-mouse-help"),
        ui::switch(
            permissions.keyboard_mouse,
            Some(move |on_off| on(Msg::Keyboard(id, on_off))),
        ),
    );
    let voice = detail_row(
        t!("host-voice"),
        t!("host-voice-permission-help"),
        ui::switch(
            permissions.voice,
            Some(move |on_off| on(Msg::GuestVoice(id, on_off))),
        ),
    );
    let handoff = app.host.handoff.is_none();
    let kick = ui::button_with(
        Kind::DestructiveSoft,
        t!("host-kick"),
        Some(Icon::UserX),
        Some(on(Msg::Kick(id))),
    );
    let kick: Element<'a, Message> = if compact(app) {
        kick.into()
    } else {
        row![
            container(rule::vertical(1)).height(Length::Fixed(size::CONTROL - 12.0)),
            kick,
        ]
        .spacing(space::S)
        .align_y(Alignment::Center)
        .into()
    };
    let actions = row![
        ui::button_with(
            Kind::Normal,
            t!("host-safety-number"),
            Some(Icon::Fingerprint),
            Some(on(Msg::Safety(id))),
        ),
        handoff_button(status, handoff),
        kick,
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .wrap()
    .vertical_spacing(space::XS);
    column![
        keyboard,
        pad_line(app, status),
        voice,
        volume,
        rule::horizontal(1),
        actions
    ]
    .spacing(space::S)
    .into()
}
