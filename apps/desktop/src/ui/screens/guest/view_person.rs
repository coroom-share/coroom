use super::*;
use iced_widget::column;

pub(super) fn person_view<'a>(
    app: &'a App,
    state: &'a State,
    member: &'a RoomMember,
) -> Element<'a, Message> {
    let talks = member_talks(state, member);
    let role = if member.guest == 0 {
        t!("room-host")
    } else {
        t!("room-guest")
    };
    let talking = || {
        overlay_text(format!(" · {}", t!("room-talking")))
            .size(type_size::CAPTION)
            .wrapping(Wrapping::None)
    };
    let facts = row![
        overlay_text(role)
            .size(type_size::CAPTION)
            .wrapping(Wrapping::None),
        ui::reserve([talking().into()], talks.then(|| talking().into())),
    ];
    let name = if member.you {
        t!("room-your-name", name = member.name.as_str())
    } else {
        member.name.clone()
    };
    let safety = (member.guest == 0 && !member.you && state.safety_number.is_some()).then(|| {
        bar_button(
            Icon::ShieldCheck,
            t!("room-check-number", name = member.name.as_str()),
            false,
            on(Msg::Safety),
        )
    });
    let picture = avatars::of_member(app, member.guest, member.you).or(member.avatar);
    let texts = column![
        text(ui::ellipsize(&name, PERSON_NAME_MAX).into_owned())
            .size(type_size::BODY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None),
        facts,
    ]
    .spacing(2)
    .width(Length::Fill);
    let head = row![
        avatars::ringed_view(app, &member.name, picture, MEMBER_AVATAR, talks),
        texts,
        ui::reserved(size::CONTROL, size::CONTROL, safety),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    let volume = if member.you {
        own_volume_row(app, state)
    } else {
        volume_row(state, member)
    };
    if member.you {
        let permissions = own_permissions(state).map(|permissions| {
            overlay_text(permissions)
                .size(type_size::CAPTION)
                .wrapping(Wrapping::WordOrGlyph)
                .into()
        });
        return column![
            head,
            ui::slot(permissions),
            ui::slot(own_pad_view(app, state)),
            volume
        ]
        .spacing(space::XXS)
        .width(Length::Fill)
        .into();
    }
    container(column![head, volume].spacing(space::XS))
        .width(Length::Fill)
        .height(Length::Fixed(PERSON_HEIGHT))
        .clip(true)
        .into()
}

pub(super) fn own_permissions(state: &State) -> Option<String> {
    let stats = state.stats.as_ref()?;
    let allowed = stats.allowed;
    let input = allowed.keyboard_mouse || allowed.gamepad_slot.is_some();
    let voice = stats.voice || stats.mic_muted;
    Some(match (input, voice) {
        (false, false) => t!("room-only-you-can-look").to_owned(),
        (_, voice) => t!(
            "room-you-can-use",
            label = crate::ui::grants::allowed(&allowed, voice)
        ),
    })
}

pub(super) fn volume_row<'a>(state: &State, member: &RoomMember) -> Element<'a, Message> {
    let leaf = member.leaf;
    let percent = state.volume(leaf);
    let muted = state.muted.contains(&leaf);
    ui::slider_with(
        0..=MAX_VOICE_VOLUME,
        percent,
        5,
        DEFAULT_VOICE_VOLUME,
        Some(mute_button(muted, on(Msg::Hear(leaf, muted)))),
        t!("room-volume-percent", percent = percent),
        SliderClass::Overlay.muted(muted),
        move |value| on(Msg::Volume(leaf, value)),
        Some(on(Msg::VolumeDone(leaf))),
    )
}

pub(super) fn own_volume_row<'a>(app: &App, state: &State) -> Element<'a, Message> {
    let stats = state.stats.as_ref();
    let voice = stats.is_some_and(|s| s.voice || s.mic_muted);
    if !voice {
        return overlay_text(t!("room-without-voice"))
            .size(type_size::CAPTION)
            .wrapping(Wrapping::WordOrGlyph)
            .into();
    }
    let muted = stats.is_some_and(|s| s.mic_muted);
    let percent = app.settings.audio.mic_volume;
    ui::slider_with(
        0..=MAX_VOICE_VOLUME,
        percent,
        5,
        DEFAULT_VOICE_VOLUME,
        Some(bar_switch(
            if muted { Icon::MicOff } else { Icon::Mic },
            if muted {
                t!("room-unmute-your-microphone")
            } else {
                t!("room-mute-you")
            },
            muted,
            false,
            on(Msg::ToggleMic),
        )),
        t!("room-volume-percent", percent = percent),
        SliderClass::Overlay.muted(muted),
        |value| on(Msg::MicVolume(value)),
        Some(on(Msg::MicVolumeDone)),
    )
}
