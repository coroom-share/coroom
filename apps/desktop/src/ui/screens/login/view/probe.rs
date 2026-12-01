use super::*;
use iced_widget::column;

pub(super) fn probe_report<'a>(app: &'a App, probe: &'a ServerProbe) -> Vec<Element<'a, Message>> {
    let state = &app.login;
    let compatible = probe.protocol == PROTOCOL_VERSION;
    let version = row![
        icon_with(Icon::Server, 20.0, SvgClass::Secondary),
        column![
            ui::strong(format!(
                "{} {}",
                if probe.name.is_empty() {
                    "Servidor"
                } else {
                    probe.name.as_str()
                },
                probe.version
            ))
            .wrapping(Wrapping::WordOrGlyph),
            ui::secondary(t!("login-protocol", protocol = probe.protocol))
        ]
        .spacing(2)
        .width(Length::Fill),
        if compatible {
            ui::status_badge(Tone::Success, t!("login-compatible"))
        } else {
            ui::status_badge(Tone::Error, t!("login-another-version"))
        },
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .padding(Padding::from([space::S, FORM_PADDING]))
    .into();
    let (udp_tone, udp_title, udp_text) = match (probe.http3, probe.udp_reachable) {
        (true, Some(false)) => (
            Tone::Warning,
            t!("login-http-3-by-udp-from-here"),
            t!("login-server-not-sees-by"),
        ),
        (true, _) => (
            Tone::Success,
            t!("login-http-3-by-udp"),
            t!("login-connection-direct-between-computers-and"),
        ),
        (false, _) => (
            Tone::Warning,
            t!("login-only-tcp"),
            t!("login-udp-not-arrives-from-is"),
        ),
    };
    let network = report_row(
        icon_with(
            if probe.http3 {
                Icon::Wifi
            } else {
                Icon::WifiOff
            },
            20.0,
            SvgClass::Tone(udp_tone),
        ),
        udp_title,
        udp_text,
        None,
    );
    let certificate: Element<'a, Message> = match &probe.untrusted {
        None => report_row(
            icon_with(Icon::ShieldCheck, 20.0, SvgClass::Tone(Tone::Success)),
            t!("login-certificate-valid"),
            t!("login-it-signature-authority-in"),
            None,
        ),
        Some(_) => {
            let (glyph, tone) = if state.trusted {
                (Icon::ShieldCheck, Tone::Success)
            } else {
                (Icon::ShieldAlert, Tone::Warning)
            };
            let trust = state
                .trusted
                .then(|| ui::status_badge(Tone::Success, t!("login-trusted")));
            let lines = fingerprint_lines(&probe.fingerprint)
                .into_iter()
                .map(|line| ui::mono(line, 13.0).wrapping(Wrapping::WordOrGlyph).into());
            row![
                icon_with(glyph, 20.0, SvgClass::Tone(tone)),
                column![
                    row![
                        column![
                            ui::strong(t!("login-certificate-self-signed")),
                            ui::secondary(t!("login-compare-is-fingerprint-with"))
                                .wrapping(Wrapping::WordOrGlyph)
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        ui::slot(trust)
                    ]
                    .spacing(space::S)
                    .align_y(Alignment::Center),
                    container(Column::with_children(lines).spacing(space::XXS))
                        .padding(Padding::from([space::XS, space::S]))
                        .width(Length::Fill)
                        .class(ContainerClass::Code),
                ]
                .spacing(space::XS)
                .width(Length::Fill),
            ]
            .spacing(space::S)
            .align_y(Alignment::Start)
            .padding(Padding::from([space::S, FORM_PADDING]))
            .into()
        }
    };
    vec![version, network, certificate]
}
