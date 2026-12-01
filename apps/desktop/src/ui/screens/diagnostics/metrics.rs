use super::*;

pub(super) fn mbps(kbps: f64) -> String {
    stats::number(kbps / 1000.0, 1)
}

pub(super) fn probe_metric(
    probe: Option<Probe>,
    kbps: Option<u32>,
    detail: &'static str,
) -> Metric {
    let kbps = probe.map(|probe| probe.kbps).or(kbps);
    let mut detail = detail.to_owned();
    if let Some(probe) = probe.filter(|probe| probe.sent > 0) {
        detail = format!(
            "{detail} · {}",
            t!(
                "diagnostics-probe-lost",
                lost = probe.lost,
                sent = probe.sent
            )
        );
    }
    Metric {
        label: t!("diagnostics-probe"),
        detail: Some(detail),
        value: kbps.map_or_else(|| "—".to_owned(), |kbps| stats::kbps(f64::from(kbps))),
        widest: widest(&stats::KBPS_WIDEST),
        technical: false,
    }
}

pub(super) fn mtu_metric() -> Metric {
    Metric {
        label: t!("diagnostics-mtu"),
        detail: Some(t!("diagnostics-mtu-detail").to_owned()),
        value: "—".to_owned(),
        widest: Vec::new(),
        technical: false,
    }
}

pub(super) fn input_value(input: Option<&InputLatency>) -> String {
    match input.filter(|input| input.samples > 0) {
        Some(input) => stats::p50_p95(input.p50_us, input.p95_us),
        None => "—".to_owned(),
    }
}

pub(super) fn guest_metrics(app: &App) -> Vec<Metric> {
    let side = &app.diagnostics.guest;
    let summary = side.summary.as_ref();
    let link = summary.and_then(|summary| summary.link.as_ref());
    vec![
        Metric {
            label: t!("diagnostics-rtt-host"),
            detail: None,
            value: guest_rtt(app).map_or_else(|| "—".to_owned(), stats::ms),
            widest: widest(&stats::MS_WIDEST),
            technical: false,
        },
        Metric {
            label: t!("diagnostics-loss"),
            detail: Some(t!("diagnostics-loss-detail").to_owned()),
            value: link.map_or_else(|| "—".to_owned(), |link| stats::percent(link.loss_percent)),
            widest: widest(&stats::PERCENT_WIDEST),
            technical: false,
        },
        mtu_metric(),
        probe_metric(side.route.probe, None, t!("diagnostics-probe-towards-you")),
        Metric {
            label: t!("diagnostics-bitrate"),
            detail: Some(t!("diagnostics-bitrate-it-limits-link").to_owned()),
            value: match (link, summary) {
                (Some(link), Some(summary)) => t!(
                    "diagnostics-bitrate-value",
                    target = mbps(f64::from(link.target_kbps)),
                    real = mbps(summary.bitrate_recent_kbps)
                ),
                _ => "—".to_owned(),
            },
            widest: vec![t!(
                "diagnostics-bitrate-value",
                target = "888,8",
                real = "888,8"
            )],
            technical: false,
        },
    ]
}

pub(super) fn host_guest_lines(
    app: &App,
    status: &GuestStatus,
    route: Option<&Route>,
) -> Vec<Line> {
    let host = &app.diagnostics.host;
    let empty = Route::default();
    let route = route.unwrap_or(&empty);
    let path = status.path.or(route.path);
    let relay = relay_line(
        app,
        path,
        status.rtt_ms,
        host.relay_unavailable.as_deref(),
        status.remote.or(route.remote),
    );
    let candidates = if route.tried_at.is_some() {
        &route.candidates
    } else {
        &status.candidates
    };
    route_lines(candidates, None, relay)
}

pub(super) fn host_guest_metrics(status: &GuestStatus, route: Option<&Route>) -> Vec<Metric> {
    vec![
        Metric {
            label: t!("diagnostics-rtt-guest"),
            detail: (status.path == Some(Path::Relayed))
                .then(|| t!("diagnostics-rtt-leg-relay").to_owned()),
            value: status.rtt_ms.map_or_else(|| "—".to_owned(), stats::ms),
            widest: widest(&stats::MS_WIDEST),
            technical: false,
        },
        mtu_metric(),
        probe_metric(
            route.and_then(|route| route.probe),
            status.link_kbps,
            t!("diagnostics-probe-towards-guest"),
        ),
        Metric {
            label: t!("diagnostics-bitrate-target"),
            detail: Some(t!("diagnostics-bitrate-it-limits-link").to_owned()),
            value: status
                .target_kbps
                .map_or_else(|| "—".to_owned(), |kbps| stats::kbps(f64::from(kbps))),
            widest: widest(&stats::KBPS_WIDEST),
            technical: false,
        },
        Metric {
            label: t!("diagnostics-entry"),
            detail: Some(t!("diagnostics-entry-detail").to_owned()),
            value: input_value(Some(&status.input)),
            widest: widest(&["88,8 ms / 88,8 ms", "888 ms / 888 ms"]),
            technical: false,
        },
    ]
}
