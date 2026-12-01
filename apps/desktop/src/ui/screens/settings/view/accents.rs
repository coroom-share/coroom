use super::*;

pub(in crate::ui::screens::settings) fn chosen_accent(app: &App) -> Option<Accent> {
    (app.settings.appearance.accent != "system").then(|| app.accent())
}

pub(in crate::ui::screens::settings) const SWATCH: f32 = 32.0;

pub(in crate::ui::screens::settings) const SWATCH_RING: f32 = 4.0;

pub(in crate::ui::screens::settings) fn system_accent_chip<'a>(
    selected: bool,
) -> Element<'a, Message> {
    let label = || {
        text(t!("settings-system"))
            .size(type_size::BODY)
            .font(coroom_ui::font::SEMIBOLD)
            .wrapping(Wrapping::None)
    };
    let checked = || -> Element<'a, Message> {
        row![icon_with(Icon::Check, 16.0, SvgClass::Accent), label()]
            .spacing(space::XS)
            .align_y(Alignment::Center)
            .into()
    };
    button(ui::steady(
        [checked()],
        if selected { checked() } else { label().into() },
    ))
    .padding(Padding::from([8.0, 14.0]))
    .class(ButtonClass::Choice { selected })
    .on_press(on(Msg::Accent("system".to_owned())))
    .into()
}

pub(in crate::ui::screens::settings) fn swatch<'a>(
    accent: Accent,
    key: String,
    selected: bool,
) -> Element<'a, Message> {
    let sample = button(if selected {
        Element::from(iced_widget::center(icon_with(
            Icon::Check,
            16.0,
            SvgClass::OnAccent,
        )))
    } else {
        ui::gap(0.0)
    })
    .width(Length::Fixed(SWATCH))
    .height(Length::Fixed(SWATCH))
    .padding(0)
    .class(ButtonClass::Swatch {
        color: accent.rgb(),
        selected: false,
    })
    .on_press(on(Msg::Accent(key)));
    ui::with_tooltip(
        container(sample).padding(SWATCH_RING).class(if selected {
            ContainerClass::AvatarRing(Tone::Info)
        } else {
            ContainerClass::Transparent
        }),
        accent_name(accent),
    )
}

pub(in crate::ui::screens::settings) fn accent_name(accent: Accent) -> String {
    match accent {
        Accent::Blue => t!("settings-accent-blue").to_owned(),
        Accent::Teal => t!("settings-accent-teal").to_owned(),
        Accent::Green => t!("settings-accent-green").to_owned(),
        Accent::Yellow => t!("settings-accent-yellow").to_owned(),
        Accent::Orange => t!("settings-accent-orange").to_owned(),
        Accent::Red => t!("settings-accent-red").to_owned(),
        Accent::Pink => t!("settings-accent-pink").to_owned(),
        Accent::Purple => t!("settings-accent-purple").to_owned(),
        Accent::Slate => t!("settings-accent-slate").to_owned(),
        Accent::Custom(rgb) => t!("settings-accent-custom", hex = rgb.to_hex()),
    }
}

pub(in crate::ui::screens::settings) fn system_accent(app: &App) -> String {
    let name = |accent: Accent| accent_name(accent).to_lowercase();
    match app.system.accent {
        Some(accent) => t!("settings-accent-system", valor = name(accent)),
        None => t!(
            "settings-accent-system-default",
            valor = name(Accent::default())
        ),
    }
}
