use super::*;
use iced_widget::column;

pub(super) fn tried_detail(app: &App, route: &Route) -> String {
    let timeout = PUNCH_TIMEOUT.as_secs();
    match route.tried_at {
        Some(at) => t!(
            "diagnostics-candidates-detail",
            ago = crate::ui::screens::settings::ago_secs(
                app.now.saturating_duration_since(at).as_secs()
            ),
            timeout = timeout
        ),
        None => t!(
            "diagnostics-candidates-detail-without-attempt",
            timeout = timeout
        ),
    }
}

pub(super) fn route_columns<'a>(
    detail: String,
    tried: bool,
    lines: Vec<Line>,
    metrics: Vec<Metric>,
) -> Element<'a, Message> {
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if !tried {
        rows.push(
            container(ui::secondary(t!("diagnostics-candidates-empty")))
                .padding(Padding::from([10.0, 16.0]))
                .into(),
        );
    }
    rows.extend(lines.into_iter().map(line_view));
    let left = section(
        section_title(t!("diagnostics-candidates-title"), Some(detail)),
        ui::boxed_list(rows),
    )
    .width(Length::FillPortion(5));
    let right = section(
        section_title(
            t!("diagnostics-link-title"),
            Some(t!("diagnostics-link-detail").to_owned()),
        ),
        ui::boxed_list(metrics.into_iter().map(metric_view).collect()),
    )
    .width(Length::FillPortion(4));
    row![left, right]
        .spacing(gap::M)
        .align_y(Alignment::Start)
        .into()
}

pub(super) fn route_banner<'a>(
    tone: Tone,
    title: String,
    text: String,
    retry: bool,
) -> Element<'a, Message> {
    let glyph = match tone {
        Tone::Success => Icon::CircleCheck,
        Tone::Warning => Icon::Warning,
        Tone::Error => Icon::CircleAlert,
        Tone::Info | Tone::Neutral | Tone::Live => Icon::Info,
    };
    let mut line = row![
        icon_with(glyph, 20.0, SvgClass::Tone(tone)),
        column![
            ui::strong(title).wrapping(Wrapping::WordOrGlyph),
            ui::body(text).wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(gap::S)
    .align_y(Alignment::Center);
    if retry {
        line = line.push(ui::button_with(
            Kind::Normal,
            t!("diagnostics-retry-now"),
            Some(Icon::Refresh),
            Some(Message::Diagnostics(Msg::Retry)),
        ));
    }
    container(line)
        .padding(Padding::from([gap::S, gap::M]))
        .width(Length::Fill)
        .class(ContainerClass::Banner(tone))
        .into()
}

pub(super) fn guest_banner<'a>(app: &App) -> Element<'a, Message> {
    let side = &app.diagnostics.guest;
    if let Some(reconnecting) = &side.reconnecting {
        return route_banner(
            Tone::Warning,
            t!(
                "diagnostics-reconnecting-title",
                attempt = reconnecting.attempt,
                of = reconnecting.of
            ),
            reconnecting.reason.clone(),
            false,
        );
    }
    match side.route.path {
        Some(Path::Relayed) => {
            let mut text = match relay_why(&side.route) {
                Some(reason) => t!("diagnostics-relay-reason", reason = reason),
                None => t!("diagnostics-relay-without-try").to_owned(),
            };
            let router_closed = side.mapping.as_ref().is_some_and(|report| {
                matches!(
                    report.outcome,
                    MappingOutcome::NoResponse
                        | MappingOutcome::Refused(_)
                        | MappingOutcome::ExternalOnly { .. }
                )
            });
            if router_closed {
                text.push(' ');
                text.push_str(t!("diagnostics-relay-router"));
            }
            text.push(' ');
            text.push_str(t!("diagnostics-relay-retry"));
            route_banner(
                Tone::Warning,
                t!("diagnostics-relay-title", host = server_host(app)),
                text,
                true,
            )
        }
        Some(Path::Direct) => route_banner(
            Tone::Success,
            match guest_rtt(app) {
                Some(rtt) => t!("diagnostics-direct-title", rtt = stats::ms(rtt)),
                None => t!("diagnostics-direct-title-without-rtt").to_owned(),
            },
            t!("diagnostics-direct-text").to_owned(),
            false,
        ),
        None => match &side.relay_unavailable {
            Some(_) => route_banner(
                Tone::Error,
                t!("diagnostics-without-relay-title").to_owned(),
                t!("diagnostics-without-relay-text").to_owned(),
                false,
            ),
            None => route_banner(
                Tone::Info,
                t!("diagnostics-connecting-title").to_owned(),
                t!("diagnostics-connecting-text").to_owned(),
                false,
            ),
        },
    }
}
