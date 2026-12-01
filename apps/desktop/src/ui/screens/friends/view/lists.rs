use super::*;
use iced_widget::column;

pub(super) fn offline_group<'a>(app: &'a App, members: Vec<&'a Friend>) -> Element<'a, Message> {
    let open = app.friends_page.show_offline;
    let toggle = coroom_ui::animate::button(
        row![
            group_title(Group::Offline.title(), members.len()),
            icon_with(
                if open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                16.0,
                SvgClass::Secondary
            ),
        ]
        .spacing(space::XXS)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 2.0,
        right: space::XXS,
        bottom: 2.0,
        left: 0.0,
    })
    .class(coroom_ui::style::ButtonClass::Flat)
    .on_press(on(Msg::ToggleOffline));
    let list = container(ui::boxed_list(
        members
            .into_iter()
            .map(|friend| friend_row(app, friend))
            .collect(),
    ))
    .padding(Padding {
        top: space::XS - 2.0,
        ..Padding::ZERO
    });
    column![
        ui::with_tooltip(
            toggle,
            if open {
                t!("friends-hide-offline")
            } else {
                t!("friends-show-offline")
            }
        ),
        Collapse::new(list, offline_shown(app))
    ]
    .into()
}

pub(super) fn add_friend(app: &App) -> Element<'_, Message> {
    let state = &app.friends_page;
    ui::card(
        column![
            row![
                container(Element::from(
                    ui::field(t!("home-username"), &state.add_name)
                        .placeholder("bea")
                        .on_input(|value| on(Msg::AddName(value)))
                        .on_submit((!state.busy).then(|| on(Msg::Add)))
                        .error(state.add_error.as_deref())
                        .id("friend-name")
                ))
                .width(Length::Fill),
                ui::button_with(
                    Kind::Primary,
                    t!("home-send-request"),
                    Some(Icon::UserPlus),
                    (!state.busy).then(|| on(Msg::Add))
                )
            ]
            .spacing(space::XS)
            .align_y(if state.add_error.is_some() {
                Alignment::Center
            } else {
                Alignment::End
            }),
            ui::caption(t!("home-request-hint")).wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(space::XS),
    )
}

pub(super) fn seat<'a>(
    app: &App,
    name: &str,
    avatar: Option<u64>,
    lamp: Option<Tone>,
) -> Element<'a, Message> {
    coroom_ui::avatar::seat_lamp(
        &app.theme,
        name,
        avatars::of(app, avatar),
        size::AVATAR,
        lamp,
        Surface::Card,
    )
}
