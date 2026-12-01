use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) const LICENSE_WIDTH: f32 = 520.0;

pub(in crate::ui::screens::settings) fn license_row<'a>(
    name: &'a str,
    license: &'a str,
) -> Element<'a, Message> {
    line(
        name,
        None,
        None,
        None,
        container(
            ui::secondary(license)
                .wrapping(Wrapping::WordOrGlyph)
                .align_x(Horizontal::Right),
        )
        .max_width(LICENSE_WIDTH)
        .padding(Padding::from([4.0, 0.0]))
        .into(),
        Density::Table,
    )
}

pub(in crate::ui::screens::settings) const BRAND_ICON: f32 = 40.0;

pub(in crate::ui::screens::settings) fn about(app: &App) -> Element<'_, Message> {
    let texts = column![
        ui::heading("coroom"),
        ui::body(t!(
            "settings-version-and-protocol",
            version = app.version,
            protocol = PROTOCOL_VERSION
        )),
        help(t!("settings-game-remote-with-friends")),
    ]
    .spacing(2)
    .width(Length::Fill);
    let notes = ui::button_with(
        Kind::Flat,
        t!("settings-notes-is-version"),
        Some(Icon::ExternalLink),
        Some(Message::OpenUrl(release_page(app.version))),
    );
    let header = row![
        icon_with(Icon::Coroom, BRAND_ICON, SvgClass::Accent),
        beside::Beside::new(texts, notes.into(), Density::Setting.text_min()),
    ]
    .spacing(space::M)
    .align_y(Alignment::Center);
    groups(vec![
        header.into(),
        ui::section(t!("settings-versions"), None, updates(app)),
        ui::section(
            t!("settings-licenses"),
            None,
            vec![
                license_row("coroom", t!("settings-license-coroom")),
                license_row(t!("settings-server"), t!("settings-license-server")),
                license_row(t!("settings-icons-lucide"), "ISC"),
                license_row(t!("settings-fonts"), t!("settings-license-fonts")),
                license_row(t!("settings-interface"), t!("settings-license-interface")),
                license_row("FFmpeg", t!("settings-license-ffmpeg")),
                license_row(
                    t!("settings-dependencies-rust"),
                    t!("settings-license-dependencies"),
                ),
            ],
        ),
    ])
}

pub(in crate::ui::screens::settings) fn preview_cue(app: &App, cue: coroom_ui::sound::Cue) {
    let notifications = &app.settings.notifications;
    let fraction = f32::from(notifications.interface_volume.min(100)) / 100.0;
    crate::ui::ui_sound::preview(
        cue,
        fraction * fraction,
        app.settings.audio.speaker.as_deref(),
    );
}

pub(in crate::ui::screens::settings) fn cue_previews<'a>() -> Element<'a, Message> {
    use coroom_ui::sound::Cue;
    let cues = [
        (t!("settings-sound-hand-over"), Cue::Hover { x: 0.5 }),
        (t!("settings-sound-push"), Cue::Press),
        (t!("settings-sound-confirm"), Cue::Confirm),
        (t!("settings-sound-turn-on"), Cue::Toggle(true)),
        (t!("settings-sound-turn-off"), Cue::Toggle(false)),
        (t!("settings-sound-open"), Cue::Open),
        (t!("settings-sound-close"), Cue::Close),
        (t!("settings-sound-change-screen"), Cue::Navigate),
        (t!("settings-sound-copied"), Cue::Copied),
        (t!("settings-sound-error"), Cue::Error),
    ];
    let buttons = cues.into_iter().map(|(label, cue)| {
        coroom_ui::animate::button(
            row![
                icon_with(Icon::Volume, 14.0, SvgClass::Text),
                text(label).size(type_size::SECONDARY)
            ]
            .spacing(space::XS)
            .align_y(Alignment::Center),
        )
        .class(ButtonClass::Normal)
        .padding(Padding::from([4.0, 10.0]))
        .cue(None)
        .on_press(Message::Settings(Msg::PreviewCue(cue)))
        .into()
    });
    setting(
        t!("settings-listen-sounds"),
        Some(
            column![
                help(t!("settings-listen-sounds-help")),
                iced_widget::Row::with_children(buttons)
                    .spacing(space::XS)
                    .wrap(),
            ]
            .spacing(space::XS)
            .into(),
        ),
        None,
        ui::gap(0.0),
    )
}
