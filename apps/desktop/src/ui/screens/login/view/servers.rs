use super::*;
use iced_widget::column;

pub(super) fn servers(app: &App) -> Element<'_, Message> {
    let state = &app.login;
    if state.restoring {
        let mut waiting = column![ui::progress(
            t!("login-recovering-session-saved"),
            None,
            phase(app),
        )]
        .spacing(space::XS);
        if let Some(silent) = silent_for(app) {
            waiting = waiting.push(silent);
        }
        waiting = waiting.push(row![
            ui::fill(),
            ui::normal(t!("app-cancel"), Some(on(Msg::CancelWait)))
        ]);
        return form_card(waiting);
    }
    let rows = app
        .settings
        .servers
        .iter()
        .map(|server| {
            let mut subtitle = server.url.clone();
            if let Some(user) = &server.username {
                subtitle = format!("{subtitle} · {user}");
            }
            let mut trailing = Vec::new();
            if server.fingerprint.is_some() {
                trailing.push(ui::status_badge(Tone::Warning, t!("login-certificate-own")));
            }
            let open = app
                .account
                .as_ref()
                .is_some_and(|account| account.server.url == server.url);
            if !open {
                trailing.push(ui::icon_button(
                    Icon::Trash,
                    t!("login-remove-server"),
                    Some(on(Msg::Forget(server.url.clone()))),
                ));
            }
            trailing.push(icon_with(Icon::ChevronRight, 18.0, SvgClass::Secondary));
            let line = ui::list_row(
                Some(icon_with(Icon::Server, 22.0, SvgClass::Accent)),
                host_of(&server.url),
                Some(subtitle),
                trailing,
            );
            button(line)
                .padding(0)
                .width(Length::Fill)
                .class(ButtonClass::Flat)
                .on_press(on(Msg::Choose(server.url.clone())))
                .into()
        })
        .collect();
    let actions = row![
        ui::fill(),
        ui::button_with(
            Kind::Normal,
            t!("login-add-server"),
            Some(Icon::Plus),
            Some(on(Msg::AddServer)),
        )
    ];
    column![
        column![ui::heading(t!("login-choose-server")), ui::boxed_list(rows)].spacing(space::S),
        actions
    ]
    .spacing(space::M)
    .into()
}
