use super::*;
use iced_widget::column;

pub(super) fn add_server(app: &App) -> Element<'_, Message> {
    let state = &app.login;
    let checking = state.probe.is_checking();
    let mut form = column![
        column![
            ui::heading(t!("login-add-server")),
            ui::secondary(t!("login-server-coroom-your")).wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(space::XXS),
        Element::from(
            ui::field(t!("login-address-server"), &state.url)
                .placeholder("https://coroom.example.com")
                .on_input(|value| on(Msg::Url(value)))
                .on_submit((!checking).then(|| on(Msg::Check)))
                .error(state.url_error.as_deref())
                .id("server-url")
        ),
    ]
    .spacing(space::M);
    let mut gap = None;
    let mut report: Vec<Element<'_, Message>> = Vec::new();
    match &state.probe {
        Probe::Idle => {}
        Probe::Checking { url, .. } => {
            form = form.push(ui::progress(
                t!("login-checking", valor = host_of(url)),
                None,
                phase(app),
            ));
        }
        Probe::Failed(err) => {
            form = form.push(
                row![
                    icon_with(Icon::CircleAlert, 16.0, SvgClass::Tone(Tone::Error)),
                    ui::secondary(t!("login-could-not-connect-err-check", err = err))
                        .class(TextClass::Tone(Tone::Error))
                        .wrapping(Wrapping::WordOrGlyph)
                        .width(Length::Fill),
                    ui::button_with(
                        Kind::Normal,
                        t!("login-retry"),
                        Some(Icon::Refresh),
                        Some(on(Msg::Check)),
                    )
                ]
                .spacing(space::XS)
                .align_y(Alignment::Center),
            );
        }
        Probe::Done { url, probe } => {
            gap = crate::update::protocol_gap(probe.protocol)
                .map(|gap| crate::ui::screens::updates::protocol_banner(app, &host_of(url), gap));
            report = probe_report(app, probe);
            if gap.is_some() {
                report.truncate(1);
            }
        }
    }
    let check = |kind: Kind| {
        ui::button_with(
            kind,
            t!("login-check"),
            Some(Icon::Refresh),
            (!checking).then(|| on(Msg::Check)),
        )
    };
    let mut actions = row![ui::fill()]
        .spacing(space::XS)
        .align_y(Alignment::Center);
    actions = match &state.probe {
        Probe::Done { .. } if gap.is_some() => actions.push(check(Kind::Primary)),
        Probe::Done { probe, .. } if probe.untrusted.is_some() && !state.trusted => {
            actions.push(check(Kind::Normal)).push(ui::button_with(
                Kind::Primary,
                t!("login-trust"),
                Some(Icon::ShieldCheck),
                Some(on(Msg::Trust)),
            ))
        }
        Probe::Done { .. } => {
            actions.push(ui::primary(t!("login-continue"), Some(on(Msg::Continue))))
        }
        _ => actions.push(check(Kind::Primary)),
    };
    let mut card = Column::new().push(container(form).padding(FORM_PADDING).width(Length::Fill));
    for line in report {
        card = card.push(iced_widget::rule::horizontal(1)).push(line);
    }
    card = card.push(iced_widget::rule::horizontal(1)).push(
        container(actions)
            .padding(Padding::from([space::M, FORM_PADDING]))
            .width(Length::Fill),
    );
    column![
        ui::slot(gap),
        container(card)
            .width(Length::Fill)
            .class(ContainerClass::Card)
    ]
    .spacing(space::S)
    .into()
}

pub(super) fn report_row<'a>(
    glyph: Element<'a, Message>,
    title: impl iced_core::text::IntoFragment<'a>,
    detail: &'a str,
    trailing: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        glyph,
        column![
            ui::strong(title).wrapping(Wrapping::WordOrGlyph),
            ui::secondary(detail).wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(2)
        .width(Length::Fill),
        ui::slot(trailing),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .padding(Padding::from([space::S, FORM_PADDING]))
    .into()
}
