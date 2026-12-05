use super::*;
use iced_widget::{column, row};

pub(super) fn room_source_card<'a>(app: &'a App, room: &'a Room) -> Element<'a, Message> {
    let state = &app.host;
    let narrow = compact(app);
    let picker: Element<'a, Message> = Collapse::new(
        container(column![rule::horizontal(1), source_picker(app)].spacing(space::S)).padding(
            Padding {
                top: space::M,
                ..Padding::ZERO
            },
        ),
        state.motion.source.shown(app.now),
    )
    .into();
    let card = |preview: Element<'a, Message>,
                info: Column<'a, Message, coroom_ui::Theme>,
                actions: Row<'a, Message, coroom_ui::Theme>|
     -> Element<'a, Message> {
        let actions = actions.spacing(space::XS).align_y(Alignment::Center);
        let content: Element<'a, Message> = if narrow {
            column![
                row![preview, info.width(Length::Fill)]
                    .spacing(space::M)
                    .align_y(Alignment::Center),
                row![ui::fill(), actions],
            ]
            .spacing(space::S)
            .into()
        } else {
            row![
                preview,
                column![info, actions].spacing(space::S).width(Length::Fill),
            ]
            .spacing(space::M)
            .align_y(Alignment::Center)
            .into()
        };
        container(column![content, picker])
            .padding(space::M)
            .width(Length::Fill)
            .class(ContainerClass::Card)
            .into()
    };
    if voice_only(state) {
        let info = column![
            ui::strong(t!("host-not-you-share-nothing")),
            ui::secondary(t!("host-not-you-share-nothing-detail")).wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(2);
        let share = ui::button_with(
            Kind::Primary,
            t!("host-share-screen-or-window"),
            Some(Icon::ShareScreen),
            (!state.changing_source).then(|| on(Msg::StartSharing)),
        );
        return card(
            grown_preview(app, placeholder(Icon::Mic, t!("host-voice-only-and-chat"))),
            info,
            row![share],
        );
    }
    let preview: Element<'a, Message> = if room.preview_unavailable {
        placeholder(Icon::Monitor, t!("host-without-view-preview"))
    } else {
        video_view(&room.preview)
    };
    let title = match (&state.switching, &state.shared) {
        (Some(switching), _) => t!("host-changing-a", que = sharing_label(switching)),
        (None, Some(shared)) => sharing_label(shared),
        (None, None) => String::new(),
    };
    let facts = match &room.codec {
        Some(codec) => codec.clone(),
        None if room.guests.is_empty() => t!("host-waiting-first-guest").to_owned(),
        None => t!("host-choosing-codec-with-your-guests").to_owned(),
    };
    let rate = room
        .guests
        .iter()
        .filter_map(|g| g.target_kbps)
        .min()
        .map(|kbps| {
            let line = |rate: &str| -> Element<'_, Message> {
                ui::secondary(format!(" · {rate}"))
                    .wrapping(Wrapping::None)
                    .into()
            };
            ui::reserve(
                stats::KBPS_WIDEST.map(line),
                Some(line(&stats::kbps(f64::from(kbps)))),
            )
            .into()
        });
    let seconds = live_seconds(app);
    let glow = live_glow(app);
    let pilot = ui::reserve(
        [live_tag(seconds.unwrap_or(0), 0.0)],
        seconds.map(|seconds| live_tag(seconds, glow)),
    );
    let title: Element<'a, Message> = if narrow {
        ui::strong(title).wrapping(Wrapping::WordOrGlyph).into()
    } else {
        ui::one_line(title, ui::strong).width(Length::Fill).into()
    };
    let facts: Element<'a, Message> = if narrow {
        ui::secondary(facts).wrapping(Wrapping::WordOrGlyph).into()
    } else {
        ui::one_line(facts, ui::secondary)
            .width(Length::Fill)
            .into()
    };
    let info = column![
        pilot,
        column![
            title,
            row![facts, ui::slot(rate)].align_y(Alignment::Center),
        ]
        .spacing(2),
    ]
    .spacing(space::XS);
    let idle = !state.changing_source && state.switching.is_none();
    let actions = row![
        ui::button_with(
            Kind::Normal,
            t!("host-change-font"),
            Some(Icon::ArrowUpDown),
            idle.then(|| on(Msg::ChangeSource(true))),
        ),
        ui::button_with(
            Kind::DestructiveSoft,
            t!("host-stop-share"),
            Some(Icon::MonitorOff),
            idle.then(|| on(Msg::StopSharing)),
        ),
    ];
    let actions = if state.changing_source {
        actions.push(ui::caption(t!("host-source-busy-reason")).wrapping(Wrapping::WordOrGlyph))
    } else {
        actions
    };
    card(grown_preview(app, preview), info, actions)
}
