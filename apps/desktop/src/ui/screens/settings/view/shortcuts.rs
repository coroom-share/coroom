use super::*;

pub(in crate::ui::screens::settings) fn shortcut_names() -> [&'static str; 9] {
    [
        t!("settings-shortcut-immersive"),
        t!("settings-shortcut-release"),
        t!("settings-shortcut-panel-connection"),
        t!("settings-shortcut-chat"),
        t!("settings-shortcut-quit"),
        t!("settings-shortcut-microphone"),
        t!("settings-shortcut-game"),
        t!("settings-shortcut-controllers"),
        t!("settings-shortcut-video"),
    ]
}

pub(in crate::ui::screens::settings) fn shortcut_row<'a>(
    app: &App,
    name: &'a str,
    context: Option<&'a str>,
    keys: Element<'a, Message>,
    capture: Option<Capture>,
) -> Element<'a, Message> {
    let capturing = capture.is_some() && app.settings_page.capturing == capture;
    let prompt = |label: &'a str| -> Element<'a, Message> {
        ui::secondary(label)
            .class(TextClass::Accent)
            .wrapping(Wrapping::None)
            .into()
    };
    let waiting = match capture {
        Some(Capture::PushToTalk) => t!("settings-press-key"),
        _ => t!("settings-press-letter"),
    };
    let keys_slot = ui::reserve(
        [
            shortcut_caps('W'),
            prompt(t!("settings-press-letter")),
            prompt(t!("settings-press-key")),
        ],
        Some(if capturing { prompt(waiting) } else { keys }),
    );
    let action = capture.map(|capture| -> Element<'a, Message> {
        if capturing {
            ui::flat(t!("settings-cancel"), Some(on(Msg::CancelCapture))).into()
        } else {
            ui::normal(t!("settings-change"), Some(on(Msg::Capture(capture)))).into()
        }
    });
    let action_slot = ui::reserve(
        [
            ui::normal(t!("settings-change"), None::<Message>).into(),
            ui::flat(t!("settings-cancel"), None::<Message>).into(),
        ],
        action,
    )
    .align_x(Horizontal::Right);
    line(
        name,
        None,
        None,
        context.map(help),
        row![keys_slot, action_slot]
            .spacing(space::L)
            .align_y(Alignment::Center)
            .into(),
        Density::Table,
    )
}

pub(in crate::ui::screens::settings) fn shortcuts(app: &App) -> Element<'_, Message> {
    let input = &app.settings.input;
    let letters = input.shortcuts.letters();
    let mut in_room: Vec<Element<'_, Message>> = shortcut_names()
        .into_iter()
        .zip(letters)
        .enumerate()
        .map(|(index, (name, letter))| {
            shortcut_row(
                app,
                name,
                None,
                shortcut_caps(letter),
                Some(Capture::Shortcut(index)),
            )
        })
        .collect();
    in_room.push(shortcut_row(
        app,
        t!("settings-push-to-talk"),
        Some(t!("settings-shortcut-push-to-talk")),
        ui::shortcut(&[app.settings.audio.push_to_talk_key.as_str()]),
        Some(Capture::PushToTalk),
    ));
    let everywhere = [
        (t!("settings-shortcut-settings"), &["Ctrl", ","][..]),
        (t!("settings-shortcut-fullscreen"), &["F11"][..]),
        (t!("settings-shortcut-close-dialogs"), &["Esc"][..]),
        (t!("settings-shortcut-quit-coroom"), &["Ctrl", "Q"][..]),
    ]
    .into_iter()
    .map(|(name, keys)| shortcut_row(app, name, None, ui::shortcut(keys), None))
    .collect();
    let defaults = input.shortcuts == Shortcuts::default();
    groups(vec![
        ui::section_with(
            t!("settings-shortcut-in-room"),
            Some(t!("settings-shortcuts-help").to_owned()),
            Some(
                ui::flat(
                    t!("settings-reset"),
                    (!defaults).then_some(on(Msg::ResetShortcuts)),
                )
                .into(),
            ),
            in_room,
        ),
        ui::section(t!("settings-shortcut-in-whole-app"), None, everywhere),
    ])
}

pub(in crate::ui::screens::settings) fn shortcut_caps<'a>(letter: char) -> Element<'a, Message> {
    let letter: &'static str = match letter.to_ascii_uppercase() {
        c @ 'A'..='Z' => LETTERS[(c as u8 - b'A') as usize],
        _ => "?",
    };
    ui::shortcut(&["Ctrl", "Alt", letter])
}

pub(in crate::ui::screens::settings) const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];
