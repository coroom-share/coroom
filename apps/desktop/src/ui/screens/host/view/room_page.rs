use super::*;
use iced_widget::column;

pub(super) fn room_quality(app: &App) -> Element<'_, Message> {
    group(
        group_head(t!("host-quality"), None, Some(preset_segmented(app))),
        column![
            ui::caption(when_summary()).wrapping(Wrapping::WordOrGlyph),
            advanced(app)
        ]
        .spacing(space::XS),
    )
    .into()
}

pub(super) fn invite_more<'a>(app: &'a App, room: &'a Room) -> Option<Element<'a, Message>> {
    let friends = app.friends.loaded()?;
    let inside: Vec<u64> = room.guests.iter().map(|status| status.user).collect();
    let rows: Vec<Element<'a, Message>> = friends
        .friends
        .iter()
        .filter(|friend| friend.online && !inside.contains(&friend.id))
        .map(|friend| {
            ui::list_row(
                Some(seat_lamp(
                    &app.theme,
                    &friend.display_name,
                    avatars::of(app, friend.avatar),
                    FRIEND_SEAT,
                    Some(Tone::Success),
                    Surface::Card,
                )),
                friend.display_name.as_str(),
                None,
                vec![
                    crate::ui::screens::home::activity_badge(friend),
                    ui::button_with(
                        Kind::Normal,
                        t!("host-invite"),
                        Some(Icon::Mail),
                        room.code.as_ref().map(|_| on(Msg::Invite(friend.id))),
                    )
                    .into(),
                ],
            )
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    Some(
        group(
            group_head(t!("host-invite-a-more-friends"), None, None),
            ui::boxed_list(rows),
        )
        .into(),
    )
}

pub(super) fn chat_panel(app: &App) -> Element<'_, Message> {
    container(chat::panel(app, chat::Surface::Window))
        .width(Length::Fixed(CHAT_WIDTH + space::M + space::S))
        .height(Length::Fill)
        .padding(Padding {
            top: space::M,
            right: space::M,
            bottom: space::M,
            left: space::S,
        })
        .into()
}

pub(super) fn room_view<'a>(app: &'a App, room: &'a Room) -> Element<'a, Message> {
    let mut notices: Vec<Element<'a, Message>> = alert_banner(app).into_iter().collect();
    if let Some(relay) = &room.relay {
        notices.push(ui::banner(
            Tone::Warning,
            t!("host-without-relay-relay-only-can-join", relay = relay),
            None,
        ));
    }
    if let Some((_, name)) = &app.host.handoff {
        notices.push(if app.host.handing_over {
            ui::banner(
                Tone::Neutral,
                t!("host-handing-over-room-a", name = name.as_str()),
                None,
            )
        } else {
            ui::banner(
                Tone::Neutral,
                t!("host-waiting-a-accept", name = name.as_str()),
                Some((t!("host-withdraw-offer"), on(Msg::CancelHandoff))),
            )
        });
    }
    let notices = (!notices.is_empty()).then(|| {
        container(Column::with_children(notices).spacing(space::M))
            .padding(Padding {
                top: space::M,
                ..Padding::ZERO
            })
            .into()
    });
    let page = Column::new()
        .spacing(space::M)
        .push(column![
            room_header(app, room),
            ui::slot(notices),
            request_tray(app, room)
        ])
        .push(room_source_card(app, room))
        .push(people_section(app, room))
        .push(group(
            group_head(t!("host-audio-and-voice"), None, None),
            ui::boxed_list(
                audio_rows(app, false)
                    .into_iter()
                    .chain(device_rows(app))
                    .collect(),
            ),
        ))
        .push(room_quality(app))
        .push(ui::slot(invite_more(app, room)));
    Row::new()
        .push(container(ui::page("room", page)).width(Length::Fill))
        .push(chat_panel(app))
        .height(Length::Fill)
        .into()
}
