use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) fn tone_label(tone: Builtin) -> &'static str {
    match tone {
        Builtin::Chime => t!("settings-tone-chime"),
        Builtin::Rise => t!("settings-tone-arrival"),
        Builtin::Fall => t!("settings-tone-farewell"),
        Builtin::Bells => t!("settings-tone-bells"),
        Builtin::Knock => t!("settings-tone-toc-toc"),
        Builtin::Arpeggio => t!("settings-tone-arpeggio"),
        Builtin::Chord => t!("settings-tone-chord"),
        Builtin::Bubble => t!("settings-tone-bubble"),
        Builtin::Ping => t!("settings-tone-flash"),
    }
}

pub(in crate::ui::screens::settings) fn sound_texts(
    event: SoundEvent,
) -> (&'static str, &'static str) {
    match event {
        SoundEvent::MemberJoined => (
            t!("settings-notice-joins-someone"),
            t!("settings-notice-joins-someone-help"),
        ),
        SoundEvent::MemberLeft => (
            t!("settings-notice-leaves-someone"),
            t!("settings-notice-leaves-someone-help"),
        ),
        SoundEvent::ChatMessage => (
            t!("settings-notice-message"),
            t!("settings-notice-message-help"),
        ),
        SoundEvent::JoinRequest => (
            t!("settings-notice-ask-join"),
            t!("settings-notice-ask-join-help"),
        ),
        SoundEvent::Invitation => (
            t!("settings-notice-invitation"),
            t!("settings-notice-invitation-help"),
        ),
        SoundEvent::Admitted => (
            t!("settings-notice-you-let-join"),
            t!("settings-notice-you-let-join-help"),
        ),
        SoundEvent::BecameHost => (t!("settings-notice-host"), t!("settings-notice-host-help")),
        SoundEvent::FriendRequest => (
            t!("settings-notice-friendship"),
            t!("settings-notice-friendship-help"),
        ),
    }
}

pub(in crate::ui::screens::settings) fn tone_options(
    event: SoundEvent,
    file: Option<&std::path::Path>,
) -> Vec<Choice<ToneOption>> {
    let default = event.default_tone();
    let mut options: Vec<Choice<ToneOption>> = std::iter::once(default)
        .chain(Builtin::ALL.into_iter().filter(|tone| *tone != default))
        .map(|tone| {
            let label = if tone == default {
                t!("settings-tone-built-in", name = tone_label(tone))
            } else {
                tone_label(tone).to_owned()
            };
            choice(ToneOption::Tone(tone), label)
        })
        .collect();
    options.push(choice(ToneOption::Off, t!("settings-tone-none")));
    if let Some(file) = file {
        let name = file.file_name().map_or_else(
            || file.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        options.push(choice(
            ToneOption::File,
            ui::ellipsize(&name, 26).into_owned(),
        ));
    }
    options.push(choice(ToneOption::Pick, t!("settings-tone-choose-file")));
    options
}

pub(in crate::ui::screens::settings) const TONE_SELECT_WIDTH: f32 = 230.0;

pub(in crate::ui::screens::settings) fn sound_row(
    app: &App,
    event: SoundEvent,
) -> Element<'_, Message> {
    let sound = app.settings.notifications.sound(event);
    let state = &app.settings_page;
    let (title, about) = sound_texts(event);
    let options = tone_options(event, sound.file.as_deref());
    let current = match sound.tone {
        SoundChoice::Tone(tone) => ToneOption::Tone(tone),
        SoundChoice::Off => ToneOption::Off,
        SoundChoice::File => ToneOption::File,
    };
    let selected = options
        .iter()
        .find(|option| option.value == current)
        .cloned();
    let mut below = column![help(about)].spacing(2);
    if let Some((_, error)) = state.sound_error.as_ref().filter(|(at, _)| *at == event) {
        below = below.push(
            row![
                icon_with(Icon::CircleAlert, 14.0, SvgClass::Tone(Tone::Error)),
                text(error)
                    .size(type_size::SECONDARY)
                    .class(TextClass::Tone(Tone::Error))
                    .wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }
    let picking = state.sound_picking.is_some();
    let select = || {
        ui::select_fixed(
            options.clone(),
            selected.clone(),
            move |option: Choice<ToneOption>| on(Msg::Tone(event, option)),
            TONE_SELECT_WIDTH,
        )
    };
    let control: Element<'_, Message> = if picking {
        ui::secondary(t!("settings-tone-choosing")).into()
    } else {
        select()
    };
    let test = ui::button_with(
        Kind::Flat,
        t!("settings-tone-try"),
        Some(Icon::Play),
        sound.is_on().then(|| on(Msg::TestSound(event))),
    );
    setting(
        title,
        Some(below.into()),
        None,
        row![
            ui::reserve([select()], Some(control)).align_x(Horizontal::Left),
            test
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
    )
}
