use super::*;
use iced_widget::column;

mod guest;
mod host;
mod parts;
mod route;
mod stages;

pub use guest::*;
use host::*;
use parts::*;
use route::*;
use stages::*;

pub(super) fn lobby_body<'a>(app: &App) -> Vec<Element<'a, Message>> {
    let relay = match &app.usage {
        Some(usage) if usage.relay_enabled => t!("diagnostics-server-relay-yes"),
        Some(_) => t!("diagnostics-server-relay-not"),
        None => "—",
    };
    let server = ui::boxed_list(vec![
        metric_view(Metric {
            label: t!("diagnostics-server"),
            detail: None,
            value: server_host(app),
            widest: Vec::new(),
            technical: true,
        }),
        metric_view(Metric {
            label: t!("diagnostics-server-state"),
            detail: None,
            value: server_state(app),
            widest: Vec::new(),
            technical: false,
        }),
        metric_view(Metric {
            label: t!("diagnostics-server-relay"),
            detail: None,
            value: relay.to_owned(),
            widest: Vec::new(),
            technical: false,
        }),
    ]);
    vec![
        route_banner(
            Tone::Info,
            t!("diagnostics-lobby-title").to_owned(),
            t!("diagnostics-lobby-text").to_owned(),
            false,
        ),
        section(section_title(t!("diagnostics-server"), None), server).into(),
        equipment(app),
    ]
}

pub(super) fn subtitle(app: &App, side: Side) -> String {
    match side {
        Side::Guest => match app
            .guest
            .as_ref()
            .and_then(|guest| guest.host_name.as_ref())
        {
            Some(host) if app.diagnostics.guest.reconnecting.is_some() => {
                t!("diagnostics-room-host-reconnecting", host = host)
            }
            Some(host) => t!("diagnostics-room-host", host = host),
            None => t!("diagnostics-host-room").to_owned(),
        },
        Side::Host => t!("diagnostics-your-room").to_owned(),
        Side::Lobby => t!("diagnostics-without-room").to_owned(),
    }
}

pub(super) fn header_badge<'a>(app: &App, side: Side) -> Element<'a, Message> {
    match side {
        Side::Guest => path_badge(app.diagnostics.guest.route.path, guest_rtt(app)),
        Side::Host => {
            let statuses = &app.diagnostics.host.statuses;
            let tone = if statuses.is_empty() {
                Tone::Neutral
            } else if statuses
                .iter()
                .any(|status| status.path == Some(Path::Relayed))
            {
                Tone::Warning
            } else {
                Tone::Success
            };
            let text = if statuses.len() == 1 {
                t!("diagnostics-badge-guest").to_owned()
            } else {
                t!("diagnostics-badge-guests", count = statuses.len())
            };
            ui::status_badge(tone, text)
        }
        Side::Lobby => app.server_badge(),
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let side = side(app);
    let header = row![
        column![
            ui::heading(t!("diagnostics-title")),
            ui::caption(subtitle(app, side))
        ]
        .spacing(2)
        .width(Length::Fill),
        header_badge(app, side),
        ui::button_with(
            Kind::Normal,
            t!("diagnostics-copy-report"),
            Some(Icon::Copy),
            Some(Message::Diagnostics(Msg::CopyReport)),
        ),
        ui::icon_button(
            Icon::Close,
            t!("app-close"),
            Some(Message::Diagnostics(Msg::Close))
        ),
    ]
    .spacing(gap::XS)
    .align_y(Alignment::Center);
    let body = match side {
        Side::Guest => guest_body(app),
        Side::Host => host_body(app),
        Side::Lobby => lobby_body(app),
    };
    container(column![
        container(header).padding(Padding {
            top: gap::S,
            right: gap::S,
            bottom: gap::S,
            left: gap::L,
        }),
        rule::horizontal(1),
        scrollable(
            container(Column::with_children(body).spacing(gap::L)).padding(Padding {
                top: gap::M,
                right: gap::L,
                bottom: gap::L,
                left: gap::L,
            })
        )
        .height(Length::Fill),
    ])
    .width(Length::Fill)
    .max_width(PANEL_WIDTH)
    .height(Length::Fill)
    .class(ContainerClass::Dialog)
    .into()
}
