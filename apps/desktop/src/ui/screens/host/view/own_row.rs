use super::*;
use iced_widget::{column, row};

pub(super) fn own_row<'a>(app: &'a App, room: &'a Room) -> Element<'a, Message> {
    let name = own_name(app);
    let voice = &room.voice;
    let talking = voice.talkers.contains(&0);
    let status = if !voice.enabled {
        t!("app-without-microphone-detail")
    } else if voice.mic_muted {
        t!("host-you-you-have-muted")
    } else {
        t!("app-microphone-open")
    };
    let mut own_tags: Vec<Element<'a, Message>> = vec![coroom_ui::tag::later(t!("host-host"))];
    if talking {
        own_tags.push(speaking_tag());
    }
    let header = row![
        avatars::ringed_view(
            app,
            &name,
            app.account.as_ref().and_then(|account| account.avatar),
            size::AVATAR,
            talking,
        ),
        column![
            name_line(t!("host-your-name", name = name.as_str()), own_tags),
            ui::one_line(status, ui::secondary).width(Length::Fill)
        ]
        .spacing(2)
        .width(Length::Fill),
        trailing(
            mute_button(voice.enabled.then_some(voice.mic_muted), compact(app)),
            compact(app)
        ),
        chevron(app, Person::Me, &name),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    let details: Element<'a, Message> = if voice.enabled {
        let muted = voice.mic_muted;
        detail_row(
            t!("host-your-voice"),
            t!("host-your-voice-help"),
            volume_slider(
                volume_width(app),
                app.settings.audio.mic_volume,
                muted,
                (Icon::Mic, Icon::MicOff),
                (
                    if muted {
                        t!("host-unmute-your-microphone").to_owned()
                    } else {
                        t!("host-mute-you").to_owned()
                    },
                    on(Msg::SelfMute(!muted)),
                ),
                |value| on(Msg::MicVolume(value)),
                on(Msg::MicVolumeDone),
            ),
        )
    } else {
        ui::secondary(t!("host-without-microphone-in-room"))
            .wrapping(Wrapping::WordOrGlyph)
            .into()
    };
    person_row(app, Person::Me, header.into(), details)
}

pub(super) fn voice_only_tag<'a>() -> Element<'a, Message> {
    ui::with_tooltip(
        coroom_ui::tag::later(t!("host-voice-only")),
        t!("host-voice-only-tip"),
    )
}

pub(super) fn video_tag<'a>(paused: bool, watching: bool) -> Option<Element<'a, Message>> {
    if paused {
        Some(voice_only_tag())
    } else {
        watching.then(|| coroom_ui::tag::later(t!("host-watching")))
    }
}

pub(super) fn state_slot<'a>(talking: bool, paused: bool, watching: bool) -> Element<'a, Message> {
    let watching_tag = || coroom_ui::tag::later(t!("host-watching"));
    let current = if talking {
        Some(speaking_tag())
    } else {
        video_tag(paused, watching)
    };
    ui::reserve([speaking_tag(), voice_only_tag(), watching_tag()], current)
        .align_x(Horizontal::Right)
        .into()
}

pub(super) fn handoff_button<'a>(status: &GuestStatus, free: bool) -> Element<'a, Message> {
    let id = status.guest;
    let button = ui::button_with(
        Kind::Normal,
        t!("host-hand-over-to-room"),
        Some(Icon::ArrowRight),
        (free && status.can_host).then(|| on(Msg::Handoff(id))),
    );
    if status.can_host {
        button.into()
    } else {
        ui::with_tooltip(button, t!("host-not-can-host"))
    }
}
