use super::*;
use iced_widget::column;

pub fn view<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    match state.phase {
        Phase::Connecting => connecting(app, state),
        Phase::Video => video(app, state),
    }
}

pub(super) fn side_panel<'a>(app: &'a App, state: &'a State, tab: Tab) -> Element<'a, Message> {
    let keys = &app.settings.input.shortcuts;
    let tab_button = |this: Tab| -> Element<'a, Message> {
        let (label, letter) = match this {
            Tab::Chat => (t!("room-tab-chat"), keys.chat),
            Tab::People => (t!("room-tab-people"), keys.pads),
            Tab::Connection => (t!("room-tab-connection"), keys.stats),
        };
        ui::with_tooltip(
            button(
                text(label)
                    .size(type_size::SECONDARY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .wrapping(Wrapping::None),
            )
            .padding(Padding::from([5.0, 10.0]))
            .class(ButtonClass::OverlayChoice {
                selected: tab == this,
                rule: 1.0,
            })
            .on_press(on(Msg::ShowTab(this))),
            format!("Ctrl+Alt+{letter}"),
        )
    };
    let tabs =
        container(iced_widget::Row::with_children(Tab::ALL.into_iter().map(tab_button)).spacing(2))
            .padding(2)
            .class(ContainerClass::OverlaySegmented);
    let header = container(
        row![
            tabs,
            ui::fill(),
            ui::with_tooltip(
                button(center(icon_with(Icon::Close, 16.0, SvgClass::Overlay)))
                    .width(Length::Fixed(28.0))
                    .height(Length::Fixed(28.0))
                    .padding(0)
                    .class(ButtonClass::Overlay { active: false })
                    .on_press(on(Msg::ClosePanel)),
                t!("room-close-panel"),
            ),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: space::XS,
        right: space::XS,
        bottom: space::XS,
        left: space::S,
    });
    let content: Element<'a, Message> = match tab {
        Tab::Chat => chat::panel(app, Surface::Overlay),
        Tab::People => people_tab(app, state),
        Tab::Connection => connection_tab(app, state),
    };
    container(column![header, content].height(Length::Fill))
        .width(Length::Fixed(size::STATS_PANEL))
        .height(Length::Fill)
        .class(ContainerClass::Overlay)
        .into()
}

pub(super) fn veil<'a>(class: ContainerClass) -> Element<'a, Message> {
    container(iced_widget::Space::new())
        .width(Length::Fill)
        .height(Length::Fill)
        .class(class)
        .into()
}
