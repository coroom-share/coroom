use super::*;
use iced_widget::{column, row};

pub(super) fn audio_row<'a>(row_data: AudioRow) -> Element<'a, Message> {
    let AudioRow {
        key,
        name,
        checked,
        note,
    } = row_data;
    let toggle = on(Msg::AppAudio(key, name.clone(), !checked));
    let label: Element<'a, Message> = if checked {
        ui::body(name).into()
    } else {
        ui::secondary(name).into()
    };
    row![
        checkbox(checked)
            .on_toggle(move |_| toggle.clone())
            .size(18.0),
        container(label).width(Length::Fill),
        ui::caption(note)
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 8.0,
        right: 16.0,
        bottom: 8.0,
        left: 44.0,
    })
    .into()
}

pub(super) fn audio_summary(app: &App) -> String {
    let state = &app.host;
    if state.mode == ShareMode::Nothing {
        return t!("host-only-your-voice").to_owned();
    }
    let Some(options) = state.current_options() else {
        return t!("host-looking").to_owned();
    };
    if let Err(why) = &options.apps {
        return t!("host-this-computer-not-separates-audio", why = why.as_str());
    }
    let names: Vec<String> = state
        .audio_rows(&app.settings.audio.excluded_apps)
        .into_iter()
        .filter(|row| row.checked)
        .map(|row| row.name)
        .collect();
    if names.is_empty() {
        t!("host-none-app-plays-now").to_owned()
    } else {
        join_names(&names)
    }
}

pub(super) fn audio_rows(app: &App, with_voice: bool) -> Vec<Element<'_, Message>> {
    let state = &app.host;
    let open = state.audio_open;
    let header = button(
        row![
            icon_with(Icon::Volume, size::ICON, SvgClass::Secondary),
            column![
                ui::body(t!("host-audio-sends")),
                ui::secondary(audio_summary(app)).wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(2)
            .width(Length::Fill),
            icon_with(
                if open {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                },
                size::ICON,
                SvgClass::Secondary
            ),
        ]
        .spacing(space::S)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([10.0, 16.0]))
    .width(Length::Fill)
    .class(ButtonClass::Flat)
    .on_press(on(Msg::AudioOpen(!open)));
    let mut rows: Vec<Element<'_, Message>> = vec![header.into()];
    if open {
        let supported = state
            .current_options()
            .is_some_and(|options| options.apps.is_ok());
        if supported {
            let subtitle = t!("host-apps-start-a-play");
            let mut list = Column::new().push(
                container(ui::caption(subtitle).wrapping(Wrapping::WordOrGlyph)).padding(Padding {
                    top: 8.0,
                    right: 16.0,
                    bottom: 0.0,
                    left: 44.0,
                }),
            );
            for audio in state.audio_rows(&app.settings.audio.excluded_apps) {
                list = list.push(audio_row(audio));
            }
            list = list.push(
                container(ui::caption(t!("host-coroom-never-sends-a-yes"))).padding(Padding {
                    top: 0.0,
                    right: 16.0,
                    bottom: 10.0,
                    left: 44.0,
                }),
            );
            rows.push(list.into());
        }
    }
    if with_voice {
        rows.push(ui::pref_row(
            t!("host-talk-by-room-with"),
            Some(t!("host-guests-you-hear-and-speaking").to_owned()),
            ui::switch(
                app.settings.audio.host_voice,
                Some(|on_off| on(Msg::Voice(on_off))),
            ),
        ));
        rows.push(ui::pref_row(
            t!("host-guests-join-muted"),
            Some(t!("host-join-muted-help").to_owned()),
            ui::switch(
                app.settings.room.guests_muted,
                Some(|on_off| on(Msg::GuestsMuted(on_off))),
            ),
        ));
    }
    rows
}
