use super::*;
use iced_widget::row;

pub(super) fn friends_live<'a>(app: &App) -> Option<Element<'a, Message>> {
    let at = app.host.friends_at?;
    let secs = app.now.saturating_duration_since(at).as_secs();
    let detail = if secs < 60 {
        t!("host-updated-ago-seconds", n = secs)
    } else {
        t!("host-updated-ago-minutes", n = secs / 60)
    };
    Some(ui::with_tooltip(
        row![ui::dot(Tone::Success), ui::caption(t!("host-ready-day"))]
            .spacing(space::XS)
            .align_y(Alignment::Center),
        detail,
    ))
}

pub(super) fn invite_card(app: &App, real: bool) -> Element<'_, Message> {
    let state = &app.host;
    let live = friends_live(app).filter(|_| app.friends.loaded().is_some());
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    match &app.friends {
        Load::Loaded(friends) if friends.friends.is_empty() => {
            rows.push(
                container(
                    ui::secondary(t!("host-without-friends")).wrapping(Wrapping::WordOrGlyph),
                )
                .padding(Padding::from([space::S, space::M]))
                .into(),
            );
        }
        Load::Loaded(friends) => {
            for friend in crate::ui::screens::home::sorted_friends(friends) {
                let id = friend.id;
                let mark: Element<'_, Message> = if friend.online {
                    checkbox(state.invite.contains(&id))
                        .on_toggle(move |marked| on(Msg::Mark(id, marked)))
                        .size(18.0)
                        .into()
                } else {
                    ui::gap(18.0)
                };
                let name: Element<'_, Message> = if friend.online {
                    ui::one_line(friend.display_name.clone(), ui::strong).into()
                } else {
                    ui::one_line(friend.display_name.clone(), ui::secondary).into()
                };
                let lamp = if friend.online {
                    Tone::Success
                } else {
                    Tone::Neutral
                };
                rows.push(
                    container(
                        row![
                            mark,
                            seat_lamp(
                                &app.theme,
                                &friend.display_name,
                                avatars::of(app, friend.avatar),
                                FRIEND_SEAT,
                                Some(lamp),
                                Surface::Card,
                            ),
                            container(name).width(Length::Fill),
                            crate::ui::screens::home::activity_badge(friend)
                        ]
                        .spacing(space::S)
                        .align_y(Alignment::Center),
                    )
                    .padding(Padding::from([6.0, space::M]))
                    .into(),
                );
            }
        }
        Load::Failed(err) => {
            rows.push(
                container(ui::banner(
                    Tone::Error,
                    err.as_str(),
                    Some((t!("host-retry"), on(Msg::ReloadFriends))),
                ))
                .padding(space::XS)
                .into(),
            );
        }
        Load::Idle | Load::Loading => {
            rows.push(
                container(ui::skeleton(t!("host-loading-your-friends"), 2))
                    .padding(Padding::from([space::S, space::M]))
                    .into(),
            );
        }
    }
    let mut list = Column::new();
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            list = list.push(rule::horizontal(1));
        }
        list = list.push(row);
    }
    let card = container(list)
        .width(Length::Fill)
        .height(if real { Length::Fill } else { Length::Shrink })
        .class(ContainerClass::Card);
    group(group_head(t!("host-a-who-invite"), None, live), card)
        .height(if real { Length::Fill } else { Length::Shrink })
        .into()
}

pub(super) const FRIEND_SEAT: f32 = 28.0;
