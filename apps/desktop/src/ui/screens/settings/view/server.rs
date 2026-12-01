use super::*;
use iced_widget::column;

pub(in crate::ui::screens::settings) fn network(app: &App) -> Element<'_, Message> {
    groups(vec![server(app), net(app)])
}

pub(in crate::ui::screens::settings) const ACCOUNT_SEAT: f32 = 40.0;

pub(in crate::ui::screens::settings) fn server(app: &App) -> Element<'_, Message> {
    let Some(account) = &app.account else {
        return ui::section(
            t!("settings-server"),
            None,
            vec![ui::empty_state(
                Icon::Server,
                t!("settings-without-session"),
                t!("settings-without-server-text"),
                None,
            )],
        );
    };
    let (tone, status) = match (app.server_status.online, app.server_status.rtt_ms) {
        (Some(false), _) => (Tone::Neutral, t!("settings-server-not-answers-short")),
        (_, Some(_)) => (Tone::Success, t!("settings-server-connected")),
        _ => (Tone::Neutral, t!("settings-server-checking")),
    };
    let seat = coroom_ui::avatar::seat_lamp(
        &app.theme,
        &account.display_name,
        avatars::of(app, account.avatar),
        ACCOUNT_SEAT,
        Some(tone),
        Surface::Card,
    );
    let mut rows = vec![line(
        account.host(),
        Some(seat),
        Some(ui::status_badge(tone, status)),
        Some(help(t!(
            "settings-session",
            name = account.display_name.as_str(),
            username = account.username.as_str()
        ))),
        ui::normal(t!("settings-change-server"), Some(Message::SwitchServer)).into(),
        Density::Setting,
    )];
    if let Some(certificate) = &account.server.fingerprint {
        rows.push(copy_row(
            t!("settings-certificate-server"),
            t!("settings-certificate-server-help"),
            certificate.as_str(),
        ));
    }
    rows.push(relay_usage(app));
    let offline = t!("settings-diagnostics-without-response").to_owned();
    let below = if app.server_status.online == Some(false) {
        help_error(offline.clone())
    } else {
        help(t!("settings-diagnostics-help"))
    };
    rows.push(setting(
        t!("settings-diagnostics"),
        Some(varying(
            vec![t!("settings-diagnostics-help").to_owned(), offline],
            below,
        )),
        None,
        ui::button_with(
            Kind::Normal,
            t!("settings-open-diagnostics"),
            Some(Icon::Stethoscope),
            Some(Message::Diagnostics(diagnostics::Msg::Open)),
        ),
    ));
    ui::section(t!("settings-server"), None, rows)
}

pub(in crate::ui::screens::settings) const RELAY_BAR: f32 = 160.0;

pub(in crate::ui::screens::settings) fn relay_reading(
    app: &App,
) -> (String, Option<String>, Option<f32>) {
    let bytes = crate::ui::stats::bytes;
    let (summary, fraction, figures) = match &app.usage {
        None => (t!("settings-relay-querying").to_owned(), None, false),
        Some(usage) if !usage.relay_enabled => {
            (t!("settings-relay-without-relay").to_owned(), None, false)
        }
        Some(usage) => match usage.quota_bytes.filter(|quota| *quota > 0) {
            Some(quota) => {
                let used = usage.bytes as f64 / quota as f64;
                let summary = if used >= 1.0 {
                    t!("settings-relay-exhausted", quota = bytes(quota))
                } else {
                    t!(
                        "settings-relay-usage-amount",
                        used = bytes(usage.bytes),
                        quota = bytes(quota),
                        percent = format!("{:.0}", used * 100.0)
                    )
                };
                (summary, Some(used.min(1.0) as f32), true)
            }
            None => (
                t!("settings-relay-without-limit", used = bytes(usage.bytes)),
                None,
                true,
            ),
        },
    };
    let stale = if figures {
        Some(t!("settings-relay-last-data", summary = summary.as_str()))
    } else if app.usage.is_none() {
        Some(t!("settings-relay-without-connection").to_owned())
    } else {
        None
    };
    (summary, stale, fraction)
}

pub(in crate::ui::screens::settings) fn relay_usage(app: &App) -> Element<'_, Message> {
    let offline = app.server_status.online == Some(false);
    let (summary, stale, fraction) = relay_reading(app);
    let bar = fraction.map(|fraction| {
        progress_bar(0.0..=1.0, fraction)
            .length(Length::Fixed(RELAY_BAR))
            .girth(Length::Fixed(METER_GIRTH))
            .class(if offline {
                ProgressClass::Tone(Tone::Neutral)
            } else if fraction >= 1.0 {
                ProgressClass::Tone(Tone::Error)
            } else if fraction >= 0.8 {
                ProgressClass::Tone(Tone::Warning)
            } else {
                ProgressClass::Accent
            })
            .into()
    });
    let shown = match &stale {
        Some(stale) if offline => stale.clone(),
        _ => summary.clone(),
    };
    let variants = std::iter::once(summary).chain(stale).collect();
    setting(
        t!("settings-relay-usage"),
        Some(
            column![
                varying(variants, help(shown)),
                note(t!("settings-relay-usage-help"))
            ]
            .spacing(2)
            .into(),
        ),
        None,
        ui::reserved(RELAY_BAR, METER_GIRTH, bar),
    )
}
