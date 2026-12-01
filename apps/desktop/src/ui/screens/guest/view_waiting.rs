use super::*;
use iced_widget::column;

pub fn room_title(state: &State) -> String {
    state.host_name.as_ref().map_or_else(
        || t!("room-room").to_owned(),
        |name| t!("room-room-name", name = name),
    )
}

pub(super) fn waiting_header<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let keys = &app.settings.input.shortcuts;
    let chat_open = state.panel == Some(Tab::Chat);
    let chat_button = ui::with_tooltip(
        button(center(icon_with(
            Icon::Chat,
            size::ICON,
            if chat_open {
                SvgClass::OnAccent
            } else {
                SvgClass::Text
            },
        )))
        .width(Length::Fixed(size::CONTROL))
        .height(Length::Fixed(size::CONTROL))
        .padding(0)
        .class(if chat_open {
            ButtonClass::Primary
        } else {
            ButtonClass::Flat
        })
        .on_press(on(Msg::TogglePanel(Tab::Chat))),
        if app.chat.ready {
            t!("room-chat", key = keys.chat)
        } else {
            t!("room-chat-with-keys").to_owned()
        },
    );
    container(
        row![
            ui::icon_button(Icon::ArrowLeft, t!("room-cancel"), Some(on(Msg::Cancel))),
            ui::heading(room_title(state)),
            ui::fill(),
            chat::with_unread(chat_button, app.chat.unread, size::CONTROL),
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center),
    )
    .height(Length::Fixed(HEADERBAR_HEIGHT))
    .padding(Padding::from([0.0, space::S]))
    .center_y(Length::Fixed(HEADERBAR_HEIGHT))
    .class(ContainerClass::Headerbar)
    .into()
}

pub(super) fn room_seats<'a>(app: &'a App, state: &'a State, with_you: bool) -> Vec<Seated<'a>> {
    let with_you = with_you && state.path.is_some();
    if state.members.is_empty() {
        let mut seats = Vec::new();
        if let Some(host) = state.host_name.as_deref() {
            seats.push(Seated::new(host));
        }
        if with_you && let Some(account) = app.account.as_ref() {
            seats
                .push(Seated::new(&account.display_name).picture(avatars::of(app, account.avatar)));
        }
        return seats;
    }
    let mut members: Vec<&RoomMember> = state.members.iter().collect();
    members.sort_by_key(|member| (member.guest != 0, member.guest));
    members
        .into_iter()
        .filter(|member| !member.you || with_you)
        .map(|member| {
            let picture = avatars::of_member(app, member.guest, member.you).or(member.avatar);
            Seated::new(&member.name)
                .picture(avatars::of(app, picture))
                .talking(member_talks(state, member))
        })
        .collect()
}

pub(super) fn own_place<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let side = seat::ROW;
    let name = app
        .account
        .as_ref()
        .map(|account| account.display_name.as_str())
        .or_else(|| {
            state
                .members
                .iter()
                .find(|member| member.you)
                .map(|member| member.name.as_str())
        });
    let seat: Element<'a, Message> = match name.filter(|_| state.path.is_some()) {
        Some(name) => avatars::view(app, name, avatars::of_member(app, 0, true), side),
        None => container(iced_widget::Space::new())
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .class(ContainerClass::SeatEmpty {
                side,
                on: coroom_ui::style::Surface::Window,
            })
            .into(),
    };
    column![
        container(seat).padding(coroom_ui::avatar::RING_PADDING),
        ui::caption(t!("room-your")).wrapping(Wrapping::None),
    ]
    .spacing(space::XXS)
    .width(Length::Fixed(seat::LABEL))
    .align_x(Alignment::Center)
    .into()
}

pub(super) fn named_row_width(people: usize, max: f32) -> f32 {
    if people == 0 {
        return 0.0;
    }
    let seats = people as f32;
    (seats * seat::LABEL + (seats - 1.0) * space::XS).min(max.max(seat::LABEL))
}

pub(super) fn named_seats(on: coroom_ui::style::Surface) -> SeatRow {
    SeatRow::default().min(0).names(SeatNames::Below).on(on)
}
