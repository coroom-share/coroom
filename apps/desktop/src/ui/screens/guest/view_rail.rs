use super::*;
use iced_widget::column;

pub fn rail_footer<'a>(app: &'a App, state: &'a State, wide: bool) -> Element<'a, Message> {
    let stats = state.stats.as_ref();
    let voice = stats.is_some_and(|s| s.voice || s.mic_muted);
    let muted = stats.is_some_and(|s| s.mic_muted);
    let (mic_icon, mic_label, mic_tip) = if !voice {
        (
            Icon::MicOff,
            t!("app-without-microphone"),
            t!("room-without-voice"),
        )
    } else if muted {
        (
            Icon::MicOff,
            t!("app-microphone-muted"),
            t!("app-unmute-your-microphone"),
        )
    } else {
        (Icon::Mic, t!("app-microphone-open"), t!("app-mute-you"))
    };
    let mic_tint = if voice && muted {
        SvgClass::Tone(Tone::Error)
    } else {
        SvgClass::Text
    };
    let on_mic = voice.then(|| on(Msg::ToggleMic));
    let away = app.away_from_room();
    let back = || Message::Navigate(Page::Host);
    let title = room_title(state);
    let room_tip = format!("{title} · {}", pill(state, app.now).label());
    let room_mark = || -> Element<'a, Message> {
        match state.host_name.as_deref() {
            Some(host) => {
                let tone = pill(state, app.now).tone.unwrap_or(Tone::Neutral);
                let lamp_box = seat::lamp(RAIL_SEAT) + 2.0 * seat::LAMP_GAP;
                let lamp = coroom_ui::animate::ToneFade::new(
                    container(iced_widget::Space::new())
                        .width(Length::Fixed(lamp_box))
                        .height(Length::Fixed(lamp_box))
                        .class(ContainerClass::SeatLamp {
                            tone,
                            on: coroom_ui::style::Surface::Sidebar,
                        }),
                    tone,
                );
                stack![
                    container(avatars::view(
                        app,
                        host,
                        avatars::of_member(app, 0, false),
                        RAIL_SEAT,
                    ))
                    .width(Length::Fixed(RAIL_MARK))
                    .height(Length::Fixed(RAIL_MARK)),
                    container(lamp)
                        .width(Length::Fixed(RAIL_MARK))
                        .height(Length::Fixed(RAIL_MARK))
                        .align_x(Horizontal::Right)
                        .align_y(Vertical::Bottom),
                ]
                .into()
            }
            None => container(icon_with(Icon::Monitor, size::ICON, SvgClass::Secondary))
                .center_x(Length::Fixed(RAIL_MARK))
                .center_y(Length::Fixed(RAIL_MARK))
                .into(),
        }
    };
    let seat_inset = (RAIL_MARK - size::ICON) / 2.0;
    let line = |icon: Icon, tint: SvgClass, label: Element<'a, Message>| -> Element<'a, Message> {
        row![icon_with(icon, size::ICON, tint), label]
            .spacing(space::XS)
            .height(Length::Fill)
            .align_y(Alignment::Center)
            .into()
    };
    let (room, mic, back): (
        Element<'a, Message>,
        Element<'a, Message>,
        Option<Element<'a, Message>>,
    ) = if wide {
        let room = container(
            row![
                room_mark(),
                Element::from(ui::one_line(title.clone(), ui::badge_text))
            ]
            .spacing(space::XS - seat_inset)
            .height(Length::Fill)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(size::CONTROL))
        .padding(Padding {
            left: space::S - seat_inset,
            right: space::S,
            ..Padding::ZERO
        })
        .center_y(Length::Fixed(size::CONTROL));
        let mic = coroom_ui::animate::button(line(
            mic_icon,
            mic_tint,
            ui::one_line(mic_label, ui::badge_text).into(),
        ))
        .width(Length::Fill)
        .height(Length::Fixed(size::CONTROL))
        .padding(Padding::from([0.0, space::S]))
        .class(ButtonClass::Flat)
        .on_press_maybe(on_mic);
        let back = away.then(|| {
            coroom_ui::animate::button(line(
                Icon::ArrowLeft,
                SvgClass::Accent,
                ui::one_line(t!("room-return-a-room"), ui::badge_text).into(),
            ))
            .width(Length::Fill)
            .height(Length::Fixed(size::CONTROL))
            .padding(Padding::from([0.0, space::S]))
            .class(ButtonClass::Flat)
            .on_press(back())
            .into()
        });
        (
            ui::rail_tooltip(room, room_tip),
            ui::rail_tooltip(mic, mic_tip),
            back,
        )
    } else {
        let room = container(room_mark())
            .center_x(Length::Fixed(size::CONTROL))
            .center_y(Length::Fixed(size::CONTROL));
        let mic = coroom_ui::animate::button(center(icon_with(mic_icon, size::ICON, mic_tint)))
            .width(Length::Fixed(size::CONTROL))
            .height(Length::Fixed(size::CONTROL))
            .padding(0)
            .class(ButtonClass::Flat)
            .press_scale(true)
            .on_press_maybe(on_mic);
        let back = away.then(|| {
            ui::rail_tooltip(
                coroom_ui::animate::button(center(icon_with(
                    Icon::ArrowLeft,
                    size::ICON,
                    SvgClass::Accent,
                )))
                .width(Length::Fixed(size::CONTROL))
                .height(Length::Fixed(size::CONTROL))
                .padding(0)
                .class(ButtonClass::Flat)
                .press_scale(true)
                .on_press(back()),
                t!("room-return-a-room"),
            )
        });
        (
            ui::rail_tooltip(room, room_tip),
            ui::rail_tooltip(mic, mic_tip),
            back,
        )
    };
    let width = if wide {
        ui::RAIL_WIDE - 2.0 * space::XS
    } else {
        ui::RAIL_ITEM
    };
    column![
        room,
        container(mic).id(iced_widget::Id::new(RAIL_MIC_ID)),
        ui::reserved(width, size::CONTROL, back),
        iced_widget::rule::horizontal(1),
    ]
    .spacing(2)
    .width(Length::Fixed(width))
    .align_x(Alignment::Center)
    .into()
}
