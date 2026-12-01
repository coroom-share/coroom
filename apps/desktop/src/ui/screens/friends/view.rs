use super::*;
use iced_widget::column;

mod lists;
mod rows;

use lists::*;
use rows::*;

pub fn view<'a>(app: &'a App) -> Element<'a, Message> {
    let state = &app.friends_page;
    let stale = home::server_down(app);
    let count: Option<Element<'a, Message>> = app.friends.loaded().map(|friends| {
        let online = friends.friends.iter().any(|friend| friend.online);
        let text = match last_known(app).filter(|_| stale) {
            Some(updated) => format!("{} · {updated}", summary(friends)),
            None => summary(friends),
        };
        let line: Element<'a, Message> = row![
            ui::dot(if online && !stale {
                Tone::Success
            } else {
                Tone::Neutral
            }),
            ui::secondary(text)
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .into();
        match updated(app).filter(|_| !stale) {
            Some(updated) => ui::with_tooltip(line, updated),
            None => line,
        }
    });
    let header = row![
        container(ui::slot(count)).width(Length::Fill),
        ui::button_with(
            if state.adding {
                Kind::Normal
            } else {
                Kind::Primary
            },
            if state.adding {
                t!("home-add-friend-close")
            } else {
                t!("home-add-friend")
            },
            (!state.adding).then_some(Icon::UserPlus),
            Some(on(Msg::ToggleAdd))
        )
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    let below = |content: Element<'a, Message>, top: f32| -> Element<'a, Message> {
        container(content)
            .padding(Padding {
                top,
                ..Padding::ZERO
            })
            .into()
    };
    let add = state.adding.then(|| below(add_friend(app), space::M));
    let mut pending = None;
    let body = match &app.friends {
        Load::Idle | Load::Loading => ui::skeleton(t!("home-loading"), 3),
        Load::Failed(err) => ui::card(ui::error_state(
            t!("home-load-failed"),
            err.as_str(),
            Some((t!("home-retry"), on(Msg::Reload))),
        )),
        Load::Loaded(friends) => {
            pending = requests(app, friends).map(|requests| below(requests, GROUP_GAP));
            if friends.friends.is_empty() {
                nobody_yet(app)
            } else {
                groups(app, friends)
            }
        }
    };
    let page = column![
        header,
        ui::slot(add),
        ui::slot(pending),
        below(body, GROUP_GAP)
    ];
    ui::page("friends", page)
}

pub(super) fn nobody_yet(app: &App) -> Element<'_, Message> {
    use coroom_ui::avatar::{SeatNames, SeatRow, seat_row};
    let mut content = column![
        seat_row(&app.theme, &[], SeatRow::default().names(SeatNames::Hidden)),
        column![
            ui::strong(t!("home-empty-title")),
            ui::secondary(t!("home-empty-text"))
                .align_x(iced_core::alignment::Horizontal::Center)
                .wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(space::XXS)
        .align_x(Alignment::Center)
        .max_width(420),
    ]
    .spacing(space::M)
    .align_x(Alignment::Center);
    if !app.friends_page.adding {
        content = content.push(ui::button_with(
            Kind::Normal,
            t!("home-add-friend"),
            Some(Icon::UserPlus),
            Some(on(Msg::ToggleAdd)),
        ));
    }
    ui::card(container(content).padding(space::L).center_x(Length::Fill))
}

pub(super) fn groups<'a>(app: &'a App, friends: &'a Friends) -> Element<'a, Message> {
    let mut out = Column::new();
    let mut first = true;
    for kind in Group::ALL {
        let members = group(friends, kind);
        if kind == Group::Offline {
            out = out.push(ui::slot((!members.is_empty()).then(|| {
                container(offline_group(app, members))
                    .padding(Padding {
                        top: if first { 0.0 } else { GROUP_GAP },
                        ..Padding::ZERO
                    })
                    .into()
            })));
            continue;
        }
        let shown = (!members.is_empty()).then(|| {
            let top = if first { 0.0 } else { GROUP_GAP };
            first = false;
            container(
                column![
                    group_title(kind.title(), members.len()),
                    ui::boxed_list(
                        members
                            .into_iter()
                            .map(|friend| friend_row(app, friend))
                            .collect()
                    )
                ]
                .spacing(space::XS),
            )
            .padding(Padding {
                top,
                ..Padding::ZERO
            })
            .into()
        });
        out = out.push(ui::slot(shown));
    }
    out.into()
}

pub(super) fn group_title<'a>(title: &'a str, count: usize) -> Element<'a, Message> {
    row![ui::strong(title), ui::secondary(count.to_string())]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .into()
}
