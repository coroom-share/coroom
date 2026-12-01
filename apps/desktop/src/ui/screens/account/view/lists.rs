use super::*;
use iced_widget::column;

pub(super) fn devices(app: &App) -> Element<'_, Message> {
    let body: Element<'_, Message> = match &app.settings_page.devices {
        Load::Idle | Load::Loading => ui::skeleton(t!("account-loading-devices"), 2),
        Load::Failed(err) => ui::card(ui::error_state(
            t!("account-could-not-load-devices"),
            err.as_str(),
            Some((
                t!("account-retry"),
                on_settings(settings::Msg::ReloadDevices),
            )),
        )),
        Load::Loaded(list) => {
            let now = now_unix();
            let rows = list
                .devices
                .iter()
                .map(|device| {
                    let current = list.current == Some(device.id);
                    let short: String = device.fingerprint.chars().take(16).collect();
                    let trailing = if current {
                        ui::status_badge(Tone::Info, t!("account-this-computer"))
                    } else {
                        ui::button_with(
                            Kind::DestructiveFlat,
                            t!("account-unlink"),
                            Some(Icon::UserX),
                            Some(on_settings(settings::Msg::Revoke {
                                id: device.id,
                                name: device.name.clone(),
                            })),
                        )
                        .into()
                    };
                    let seen = if current {
                        t!("account-now-same").to_owned()
                    } else {
                        ago(device.last_seen_at, now)
                    };
                    ui::list_row(
                        Some(icon_with(Icon::Laptop, 22.0, SvgClass::Secondary)),
                        device.name.as_str(),
                        Some(t!("account-seen-fingerprint", seen = seen, short = short)),
                        vec![trailing],
                    )
                })
                .collect();
            ui::boxed_list(rows)
        }
    };
    column![
        column![
            ui::strong(t!("account-devices")),
            ui::secondary(t!("account-devices-help")).wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(2),
        body
    ]
    .spacing(space::XS)
    .into()
}

pub(super) fn peers(app: &App) -> Element<'_, Message> {
    let rows: Vec<Element<'_, Message>> = if app.settings.peers.is_empty() {
        vec![
            container(ui::secondary(t!("account-safety-numbers-empty")))
                .padding(Padding::from([12.0, 16.0]))
                .into(),
        ]
    } else {
        app.settings
            .peers
            .iter()
            .enumerate()
            .take(8)
            .map(|(index, peer)| {
                let preview: String = peer.safety_number.chars().take(17).collect();
                ui::list_row(
                    Some(ui::avatar(&app.theme, &peer.name, size::AVATAR)),
                    peer.name.as_str(),
                    Some(t!("account-number-truncated", preview = preview)),
                    vec![
                        ui::normal(
                            t!("account-see"),
                            Some(on_settings(settings::Msg::Peer(index))),
                        )
                        .into(),
                    ],
                )
            })
            .collect()
    };
    ui::section(
        t!("account-safety-numbers"),
        Some(t!("account-safety-numbers-help").to_owned()),
        rows,
    )
}

pub(super) fn copy_row<'a>(
    title: &'a str,
    subtitle: &'a str,
    value: &'a str,
) -> Element<'a, Message> {
    row![
        column![
            ui::body(title),
            ui::secondary(subtitle).wrapping(Wrapping::WordOrGlyph),
            container(ui::mono(value, type_size::SECONDARY).wrapping(Wrapping::WordOrGlyph))
                .padding(Padding::from([6.0, 10.0]))
                .width(Length::Fill)
                .class(ContainerClass::Code),
        ]
        .spacing(2)
        .width(Length::Fill),
        ui::button_with(
            Kind::Normal,
            t!("account-copy"),
            Some(Icon::Copy),
            Some(Message::Copy(value.to_owned())),
        )
    ]
    .spacing(space::M)
    .align_y(Alignment::Center)
    .padding(Padding::from([10.0, 16.0]))
    .into()
}
