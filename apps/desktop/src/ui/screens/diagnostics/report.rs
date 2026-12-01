use super::*;

pub(super) fn doctor_lines(lines: &[String]) -> Vec<String> {
    const PRIVATE: [&str; 3] = ["Data directory", "Log", "System keyring"];
    const DEVICE_LINES: [&str; 4] = ["microphone:", "output:", "application:", "devices"];
    let mut out = Vec::new();
    let mut block = "";
    for line in lines {
        let nested = line.starts_with(' ');
        if !nested {
            block = line.as_str();
        }
        let private = if nested {
            block.starts_with("Audio")
                && DEVICE_LINES
                    .iter()
                    .any(|prefix| line.trim_start().starts_with(prefix))
        } else {
            PRIVATE.iter().any(|prefix| line.starts_with(prefix))
        };
        if !private {
            out.push(translated(line));
        }
    }
    out
}

pub fn report(app: &App) -> String {
    let mut out: Vec<String> = vec![t!("diagnostics-report-title", version = app.version)];
    let side = side(app);
    let role = match side {
        Side::Guest => t!("diagnostics-anon-guest"),
        Side::Host => t!("diagnostics-anon-host"),
        Side::Lobby => t!("diagnostics-without-room"),
    };
    out.push(format!("{}: {role}", t!("diagnostics-report-paper")));
    out.push(format!(
        "{}: {}",
        t!("diagnostics-server"),
        server_state(app)
    ));
    match side {
        Side::Guest => guest_report(app, &mut out),
        Side::Host => host_report(app, &mut out),
        Side::Lobby => {}
    }
    if let Some(lines) = &app.diagnostics.doctor {
        out.push(String::new());
        out.push(format!("{}:", t!("diagnostics-computer")));
        out.extend(
            doctor_lines(lines)
                .into_iter()
                .map(|line| format!("  {line}")),
        );
    }
    let mut text = out.join("\n");
    text.push('\n');
    scrub(&text, &private_names(app))
}

pub(super) fn path_word(path: Option<Path>) -> &'static str {
    match path {
        Some(Path::Direct) => t!("diagnostics-report-path-direct"),
        Some(Path::Relayed) => t!("diagnostics-report-path-relay"),
        None => t!("diagnostics-report-path-connecting"),
    }
}

pub(super) fn push_lines(out: &mut Vec<String>, lines: &[Line], metrics: &[Metric], indent: &str) {
    out.push(format!("{indent}{}:", t!("diagnostics-candidates-title")));
    for line in lines {
        let detail = line
            .detail
            .as_ref()
            .map_or_else(String::new, |detail| format!(" ({detail})"));
        out.push(format!(
            "{indent}  - {}: {}. {}{detail}",
            line.title, line.result, line.explanation
        ));
    }
    out.push(format!("{indent}{}:", t!("diagnostics-link-title")));
    for metric in metrics {
        let detail = metric
            .detail
            .as_ref()
            .map_or_else(String::new, |detail| format!(" ({detail})"));
        out.push(format!(
            "{indent}  - {}: {}{detail}",
            metric.label, metric.value
        ));
    }
}

pub(super) fn guest_report(app: &App, out: &mut Vec<String>) {
    let side = &app.diagnostics.guest;
    out.push(format!(
        "{}: {}",
        t!("diagnostics-report-path"),
        path_word(side.route.path)
    ));
    if side.route.path == Some(Path::Relayed) {
        let reason = relay_why(&side.route)
            .unwrap_or_else(|| t!("diagnostics-relay-without-try").to_owned());
        let detail = relay_detail(&side.route).map_or_else(String::new, |d| format!(" ({d})"));
        out.push(format!(
            "{}: {reason}{detail}",
            t!("diagnostics-report-reason")
        ));
    }
    if let Some(reconnecting) = &side.reconnecting {
        out.push(format!(
            "{}: {}",
            t!(
                "diagnostics-reconnecting-title",
                attempt = reconnecting.attempt,
                of = reconnecting.of
            ),
            reconnecting.reason
        ));
    }
    out.push(String::new());
    push_lines(out, &guest_lines(app), &guest_metrics(app), "");
    if let Some(summary) = &side.summary
        && let (Some(p50), Some(p95)) = (
            groups(summary, Percentile::P50),
            groups(summary, Percentile::P95),
        )
    {
        out.push(t!(
            "diagnostics-report-stages",
            frames = summary.frames_in_window
        ));
        for (index, (p50, p95)) in p50.iter().zip(p95).enumerate() {
            out.push(format!(
                "  - {}: {} / {}",
                group_label(index),
                ms_us(*p50),
                ms_us(p95)
            ));
        }
        let (video50, input50, added50) = totals(summary, Percentile::P50);
        let (video95, input95, added95) = totals(summary, Percentile::P95);
        for (label, p50, p95) in [
            (t!("diagnostics-video-total"), video50, video95),
            (t!("diagnostics-entry"), input50, input95),
            (t!("diagnostics-added"), added50, added95),
        ] {
            out.push(format!("  - {label}: {p50} / {p95}"));
        }
        if let Some(video) = &summary.video {
            out.push(format!("  - {video}"));
        }
    }
}

pub(super) fn host_report(app: &App, out: &mut Vec<String>) {
    let host = &app.diagnostics.host;
    if host.statuses.is_empty() {
        out.push(t!("diagnostics-report-nobody").to_owned());
    }
    for (index, status) in host.statuses.iter().enumerate() {
        let route = host.routes.get(&status.guest);
        out.push(String::new());
        out.push(format!(
            "{}: {}",
            t!("diagnostics-anon-guest-n", n = index + 1),
            path_word(status.path)
        ));
        if status.path == Some(Path::Relayed)
            && let Some(reason) = route.and_then(relay_why)
        {
            let detail = route
                .and_then(relay_detail)
                .map_or_else(String::new, |d| format!(" ({d})"));
            out.push(format!(
                "  {}: {reason}{detail}",
                t!("diagnostics-report-reason")
            ));
        }
        push_lines(
            out,
            &host_guest_lines(app, status, route),
            &host_guest_metrics(status, route),
            "  ",
        );
    }
    out.push(t!("diagnostics-stages-host").to_owned());
}

pub(super) fn server_state(app: &App) -> String {
    match (app.server_status.online, app.server_status.rtt_ms) {
        (Some(true), Some(rtt)) => t!("diagnostics-server-answers", rtt = stats::ms(rtt)),
        (Some(true), None) => t!("diagnostics-server-answers-without-rtt").to_owned(),
        (Some(false), _) => t!("diagnostics-server-not-answers").to_owned(),
        (None, _) => t!("diagnostics-server-without-check").to_owned(),
    }
}
