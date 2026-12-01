use super::*;

pub(super) fn bar_button<'a>(
    glyph: Icon,
    tip: impl text::IntoFragment<'a>,
    active: bool,
    message: Message,
) -> Element<'a, Message> {
    let svg = if active {
        SvgClass::OnAccent
    } else {
        SvgClass::Overlay
    };
    ui::with_tooltip(
        button(center(icon_with(glyph, 18.0, svg)))
            .width(Length::Fixed(size::CONTROL))
            .height(Length::Fixed(size::CONTROL))
            .padding(0)
            .class(ButtonClass::Overlay { active })
            .on_press(message),
        tip,
    )
}

pub(super) fn bar_switch<'a>(
    glyph: Icon,
    tip: impl text::IntoFragment<'a>,
    off: bool,
    active: bool,
    message: Message,
) -> Element<'a, Message> {
    stack![
        container(iced_widget::Space::new())
            .width(Length::Fixed(size::CONTROL))
            .height(Length::Fixed(size::CONTROL))
            .class(if off && !active {
                ContainerClass::OverlaySegmented
            } else {
                ContainerClass::Transparent
            }),
        bar_button(glyph, tip, active, message),
    ]
    .into()
}

pub(super) fn overlay_text<'a>(
    content: impl text::IntoFragment<'a>,
) -> iced_widget::Text<'a, coroom_ui::Theme, coroom_ui::Renderer> {
    text(content)
        .size(type_size::SECONDARY)
        .class(TextClass::OverlaySecondary)
}

pub(super) fn dark(app: &App) -> &Palette {
    &app.dark
}

pub(super) fn bar_facts(state: &State) -> String {
    if state.voice_only() {
        return t!("room-voice-only").to_owned();
    }
    let mut facts = Vec::new();
    if let Some(codec) = state.codec.as_ref().and_then(|c| c.split(' ').next()) {
        facts.push(codec.to_owned());
    }
    let summary = state.stats.as_ref().map(|stats| &stats.summary);
    if let Some((_, height)) = state.feed.frame_size() {
        let fps = summary.map_or(0.0, |summary| summary.fps_recent);
        facts.push(if fps >= 1.0 {
            format!("{height}p{:.0}", fps)
        } else {
            format!("{height}p")
        });
    }
    if state.dimmed() {
        facts.push("—".to_owned());
    } else if let Some(summary) = summary {
        facts.push(stats::kbps(summary.bitrate_recent_kbps));
    }
    facts.join(" · ")
}

pub(super) fn bar_group<'a>(buttons: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    container(
        iced_widget::Row::with_children(buttons)
            .spacing(GROUP_SPACING)
            .align_y(Alignment::Center),
    )
    .padding(GROUP_PADDING)
    .class(ContainerClass::OverlaySegmented)
    .into()
}

pub(super) fn voice_group<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let stats_now = state.stats.as_ref();
    let mic_muted = stats_now.is_some_and(|s| s.mic_muted);
    let voice = stats_now.is_some_and(|s| s.voice || s.mic_muted);
    let game_muted = stats_now.is_some_and(|s| s.game_muted);
    let keys = &app.settings.input.shortcuts;
    let mic = voice.then(|| {
        bar_switch(
            if mic_muted { Icon::MicOff } else { Icon::Mic },
            if mic_muted {
                t!("room-unmute-microphone", key = keys.mic)
            } else {
                t!("room-mute-microphone", key = keys.mic)
            },
            mic_muted,
            false,
            on(Msg::ToggleMic),
        )
    });
    let sound = bar_switch(
        if game_muted {
            Icon::VolumeOff
        } else {
            Icon::Volume
        },
        t!("room-sound-game-tip", key = keys.game),
        game_muted,
        state.sound_menu,
        on(Msg::ToggleSoundMenu),
    );
    let video = bar_switch(
        if state.video_off {
            Icon::MonitorOff
        } else {
            Icon::Monitor
        },
        if state.video_off {
            t!("room-turn-on-video-tip", key = keys.video)
        } else {
            t!("room-turn-off-video", key = keys.video)
        },
        state.video_off,
        false,
        on(Msg::ToggleVideo),
    );
    bar_group(vec![
        ui::reserved(size::CONTROL, size::CONTROL, mic),
        sound,
        video,
    ])
}
