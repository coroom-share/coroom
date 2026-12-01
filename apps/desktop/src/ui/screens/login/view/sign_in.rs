use super::*;
use iced_widget::column;

pub(super) fn sign_in(app: &App) -> Element<'_, Message> {
    let state = &app.login;
    let host = state
        .server
        .as_ref()
        .map(|server| host_of(&server.url))
        .unwrap_or_default();
    let submit = (!state.busy).then(|| on(Msg::Submit));
    let mut heading = column![ui::heading(if state.invitation {
        t!("login-create-account-in-host", host = host)
    } else {
        t!("login-sign-in-in-host", host = host)
    })]
    .spacing(space::XXS);
    if state.invitation {
        heading = heading
            .push(ui::secondary(t!("login-with-code-invitation")).wrapping(Wrapping::WordOrGlyph));
    }
    let mut form = Column::new().spacing(space::M).push(heading);
    if state.invitation {
        form = form.push(Element::from(
            ui::field(t!("login-code-invitation"), &state.code)
                .placeholder(t!("login-abcd-efgh-jklm"))
                .monospace()
                .on_input(|value| on(Msg::Code(value)))
                .error(state.errors.code.as_deref())
                .id("invite-code"),
        ));
    }
    form = form.push(Element::from(
        ui::field(t!("login-user"), &state.username)
            .placeholder("ana")
            .on_input(|value| on(Msg::Username(value)))
            .on_submit(submit.clone())
            .error(state.errors.username.as_deref())
            .id("username"),
    ));
    if state.invitation {
        form = form.push(Element::from(
            ui::field(t!("login-name-visible"), &state.display_name)
                .placeholder(t!("login-ana"))
                .on_input(|value| on(Msg::DisplayName(value)))
                .hint(Some(t!("login-it-see-your-friends-yes")))
                .id("display-name"),
        ));
    }
    form = form.push(Element::from(
        ui::field(
            if state.invitation {
                t!("login-password-new")
            } else {
                t!("login-password")
            },
            &state.password,
        )
        .secure(true)
        .on_input(|value| on(Msg::Password(value)))
        .on_submit(submit.clone())
        .error(state.errors.password.as_deref())
        .hint(state.invitation.then_some(t!("login-less-12-characters")))
        .id("password"),
    ));
    if state.invitation {
        form = form.push(Element::from(
            ui::field(t!("login-repeat-password"), &state.password2)
                .secure(true)
                .on_input(|value| on(Msg::Password2(value)))
                .on_submit(submit.clone())
                .error(state.errors.password2.as_deref())
                .id("password2"),
        ));
    }
    form = form.push(Element::from(
        ui::field(t!("login-name-this-device"), &state.device)
            .on_input(|value| on(Msg::Device(value)))
            .error(state.errors.device.as_deref())
            .hint(Some(t!("login-appears-in-account-devices")))
            .id("device"),
    ));
    let main: Element<'_, Message> = if state.busy {
        row![
            ui::flat(t!("app-cancel"), Some(on(Msg::CancelWait))),
            container(ui::progress(
                if state.invitation {
                    t!("login-creating-account")
                } else {
                    t!("login-starting-session")
                },
                None,
                phase(app),
            ))
            .width(Length::Fixed(180.0))
        ]
        .spacing(space::S)
        .align_y(Alignment::Center)
        .into()
    } else {
        ui::primary(
            if state.invitation {
                t!("login-create-account")
            } else {
                t!("login-sign-in")
            },
            submit,
        )
        .into()
    };
    let switch = ui::button_with(
        Kind::Link,
        if state.invitation {
            t!("login-already-i-have-account")
        } else {
            t!("login-i-have-code-invitation")
        },
        Some(if state.invitation {
            Icon::LogIn
        } else {
            Icon::Key
        }),
        Some(on(Msg::ToggleInvitation)),
    )
    .padding(Padding::from([8.0, 0.0]));
    let mut actions = column![
        row![switch, ui::fill(), main]
            .spacing(space::XS)
            .align_y(Alignment::Center)
    ]
    .spacing(space::XS);
    if let Some(silent) = silent_for(app) {
        actions = actions.push(row![ui::fill(), silent]);
    }
    form_card(form.push(actions))
}
