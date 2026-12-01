use super::*;
use iced_widget::column;

mod lists;
mod security;

use lists::*;
use security::*;

pub fn view(app: &App) -> Element<'_, Message> {
    let mut page = Column::new().spacing(space::L);
    let Some(account) = &app.account else {
        return ui::page(
            "account",
            ui::empty_state(
                Icon::UserRound,
                t!("account-without-session"),
                t!("account-without-session-text"),
                None,
            ),
        );
    };
    page = page.push(profile(app, account));
    page = page.push(server(account));
    page = page.push(devices(app));
    page = page.push(peers(app));
    page = page.push(security_details(app, account));
    ui::page("account", page)
}

pub(super) fn profile<'a>(app: &'a App, account: &'a AccountInfo) -> Element<'a, Message> {
    let state = match app.server_status.online {
        Some(true) => Some(ui::status_badge(Tone::Success, t!("account-connected"))),
        Some(false) => Some(ui::status_badge(
            Tone::Neutral,
            t!("account-without-connection"),
        )),
        None => None,
    };
    let identity = row![
        coroom_ui::avatar::seat_lamp(
            &app.theme,
            &account.display_name,
            avatars::of(app, account.avatar),
            avatars::SETTINGS_SIDE,
            app.own_lamp(),
            Surface::Card,
        ),
        column![
            ui::heading(account.display_name.as_str()).wrapping(Wrapping::WordOrGlyph),
            ui::secondary(t!(
                "account-user-in-this-computer",
                username = account.username,
                device = account.device
            ))
            .wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(2)
        .width(Length::Fill),
        ui::slot(state),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .padding(Padding::from([space::S, space::M]));
    let mut rows: Vec<Element<'a, Message>> = vec![identity.into()];
    rows.extend(avatars::settings_row(app));
    ui::section(t!("account-profile"), None, rows)
}

pub(super) fn server<'a>(account: &'a AccountInfo) -> Element<'a, Message> {
    let row = ui::list_row(
        Some(icon_with(Icon::Server, 22.0, SvgClass::Secondary)),
        account.host(),
        Some(t!("account-server-help").to_owned()),
        vec![
            ui::normal(t!("account-change-server"), Some(Message::SwitchServer)).into(),
            ui::button_with(
                Kind::DestructiveSoft,
                t!("account-sign-out"),
                Some(Icon::LogOut),
                Some(Message::SignOut),
            )
            .into(),
        ],
    );
    ui::section(t!("account-server"), None, vec![row])
}

pub(super) fn ago(unix: i64, now: i64) -> String {
    settings::ago_secs((now - unix).max(0) as u64)
}

pub(super) fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}
