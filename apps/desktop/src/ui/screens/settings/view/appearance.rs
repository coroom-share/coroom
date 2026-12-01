use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) fn appearance(app: &App) -> Element<'_, Message> {
    let current = &app.settings.appearance;
    let theme = ui::segmented(vec![
        (
            t!("settings-system").to_owned(),
            on(Msg::Theme(ThemeChoice::System)),
            current.theme == ThemeChoice::System,
        ),
        (
            t!("settings-light").to_owned(),
            on(Msg::Theme(ThemeChoice::Light)),
            current.theme == ThemeChoice::Light,
        ),
        (
            t!("settings-dark").to_owned(),
            on(Msg::Theme(ThemeChoice::Dark)),
            current.theme == ThemeChoice::Dark,
        ),
    ]);
    let system_theme = t!(
        "settings-still-system",
        valor = match app.system.mode {
            Some(coroom_ui::theme::Mode::Dark) => t!("settings-now-dark"),
            Some(coroom_ui::theme::Mode::Light) => t!("settings-now-light"),
            None => t!("settings-without-preference-light"),
        }
    );
    let theme_hint = match current.theme {
        ThemeChoice::System => system_theme.clone(),
        ThemeChoice::Light => t!("settings-always-light").to_owned(),
        ThemeChoice::Dark => t!("settings-always-dark").to_owned(),
    };
    let theme_variants = vec![
        system_theme,
        t!("settings-always-light").to_owned(),
        t!("settings-always-dark").to_owned(),
    ];
    let follows_system = current.accent == "system";
    let mut swatches = Row::new()
        .spacing(space::XXS)
        .align_y(Alignment::Center)
        .push(system_accent_chip(follows_system))
        .push(ui::gap(space::XXS));
    let chosen = chosen_accent(app);
    for accent in Accent::NAMED {
        swatches = swatches.push(swatch(accent, accent.key(), chosen == Some(accent)));
    }
    let system_accent = t!(
        "settings-accent-system",
        valor = app.system.accent.unwrap_or_default().label(),
        source = app.system.source
    );
    let accent_hint = if follows_system {
        system_accent.clone()
    } else {
        app.accent().label()
    };
    let mut accent_variants = vec![system_accent];
    accent_variants.extend(Accent::NAMED.iter().map(|accent| accent.label()));
    let from_desktop = app.system.font.as_deref().is_some_and(|font| {
        coroom_ui::font::family_of(font).eq_ignore_ascii_case(app.fonts.family)
    });
    let font_hint = if from_desktop {
        t!("settings-font-desktop", family = app.fonts.family)
    } else if app.fonts.is_embedded() {
        t!("settings-font-bundled", family = app.fonts.family)
    } else {
        t!("settings-font-installed", family = app.fonts.family)
    };
    let motion = ui::segmented(vec![
        (
            t!("settings-system").to_owned(),
            on(Msg::Motion(MotionChoice::System)),
            current.motion == MotionChoice::System,
        ),
        (
            t!("settings-full").to_owned(),
            on(Msg::Motion(MotionChoice::Full)),
            current.motion == MotionChoice::Full,
        ),
        (
            t!("settings-reduced").to_owned(),
            on(Msg::Motion(MotionChoice::Reduced)),
            current.motion == MotionChoice::Reduced,
        ),
    ]);
    let system_motion = app.system.motion();
    let system_motion_hint = t!(
        "settings-still-system",
        valor = if system_motion.is_off() {
            t!("settings-now-without-animations")
        } else if system_motion.is_reduced() {
            t!("settings-now-reduced")
        } else {
            t!("settings-now-full")
        }
    );
    let motion_hint = match current.motion {
        MotionChoice::System => system_motion_hint.clone(),
        MotionChoice::Reduced => t!("settings-only-fades-short").to_owned(),
        MotionChoice::Full => t!("settings-always-full").to_owned(),
    };
    let motion_variants = vec![
        system_motion_hint,
        t!("settings-only-fades-short").to_owned(),
        t!("settings-always-full").to_owned(),
    ];
    groups(vec![
        ui::section(
            t!("settings-colors"),
            None,
            vec![
                setting(
                    t!("settings-theme"),
                    Some(varying(theme_variants, help(theme_hint))),
                    None,
                    theme,
                ),
                setting(
                    t!("settings-color-accent"),
                    Some(
                        column![varying(accent_variants, help(accent_hint)), swatches.wrap()]
                            .spacing(space::XS)
                            .into(),
                    ),
                    None,
                    ui::gap(0.0),
                ),
            ],
        ),
        ui::section(
            t!("settings-text-and-motion"),
            None,
            vec![
                setting(
                    t!("settings-font"),
                    Some(help(font_hint)),
                    None,
                    ui::with_tooltip(
                        icon_with(Icon::Lock, 16.0, SvgClass::Secondary),
                        t!("settings-font-system"),
                    ),
                ),
                setting(
                    t!("settings-animations"),
                    Some(varying(motion_variants, help(motion_hint))),
                    None,
                    motion,
                ),
            ],
        ),
    ])
}
