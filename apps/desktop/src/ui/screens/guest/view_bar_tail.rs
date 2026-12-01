use super::*;
use iced_widget::column;

pub(super) fn bar_tail<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let keys = &app.settings.input.shortcuts;
    let allowed = state.stats.as_ref().map(|s| s.allowed).unwrap_or_default();
    let control = allowed.keyboard_mouse.then(|| {
        if state.video_off {
            let paused = button(center(
                iced_widget::svg::Svg::<'a, coroom_ui::Theme>::new(Icon::Pointer.handle())
                    .width(Length::Fixed(18.0))
                    .height(Length::Fixed(18.0))
                    .opacity(PAUSED_OPACITY)
                    .class(SvgClass::Overlay),
            ))
            .width(Length::Fixed(size::CONTROL))
            .height(Length::Fixed(size::CONTROL))
            .padding(0)
            .class(ButtonClass::Overlay { active: false });
            return ui::with_tooltip(
                bar_group(vec![paused.into()]),
                t!("room-in-pause-without-video"),
            );
        }
        bar_group(vec![bar_button(
            Icon::Pointer,
            t!("room-mode-immersive", key = keys.immersive),
            state.immersive,
            on(Msg::ToggleImmersive),
        )])
    });
    let tab_button = |this: Tab| -> Element<'a, Message> {
        let active = state.panel == Some(this);
        let message = on(Msg::TogglePanel(this));
        match this {
            Tab::Chat => chat::with_unread(
                bar_button(
                    Icon::Chat,
                    t!("room-chat", key = keys.chat),
                    active,
                    message,
                ),
                app.chat.unread,
                size::CONTROL,
            ),
            Tab::People => bar_button(
                Icon::Users,
                t!("room-people", key = keys.pads),
                active,
                message,
            ),
            Tab::Connection => bar_button(
                Icon::Activity,
                t!("room-connection", key = keys.stats),
                active,
                message,
            ),
        }
    };
    let tabs: Vec<Element<'a, Message>> = Tab::ALL.into_iter().map(tab_button).collect();
    let fullscreen = bar_button(
        if app.fullscreen {
            Icon::Minimize
        } else {
            Icon::Maximize
        },
        t!("room-fullscreen-f11"),
        app.fullscreen,
        on(Msg::ToggleFullscreen),
    );
    let leave = button(
        row![
            icon_with(Icon::LogOut, 16.0, SvgClass::OnDestructive),
            text(t!("room-quit"))
                .size(type_size::BODY)
                .font(coroom_ui::font::SEMIBOLD)
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8.0, 14.0]))
    .class(ButtonClass::Destructive)
    .on_press(on(Msg::Leave));
    row![
        ui::reserved(SINGLE_GROUP, SINGLE_GROUP, control),
        bar_group(tabs),
        fullscreen,
        container(leave).padding(Padding {
            left: space::XXS,
            ..Padding::ZERO
        }),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center)
    .into()
}

pub(super) fn top_bar<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let title = column![
        ui::one_line(room_title(state), |content| {
            text(content)
                .size(type_size::BODY)
                .font(coroom_ui::font::SEMIBOLD)
                .class(TextClass::Overlay)
        }),
        ui::one_line(bar_facts(state), |content| {
            overlay_text(content).size(type_size::CAPTION)
        }),
    ]
    .spacing(1)
    .width(Length::Fill);
    container(
        row![
            ui::reserve([pill_view(app, state)], None),
            container(title)
                .width(Length::Fill)
                .padding(Padding {
                    left: space::XXS,
                    ..Padding::ZERO
                })
                .clip(true),
            voice_group(app, state),
            bar_tail(app, state),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([0.0, space::S]))
    .height(Length::Fixed(size::VIDEO_BAR))
    .center_y(Length::Fixed(size::VIDEO_BAR))
    .width(Length::Fill)
    .class(ContainerClass::Overlay)
    .into()
}
