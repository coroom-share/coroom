use super::*;

pub(super) fn router_line(report: &MappingReport) -> Line {
    let title = t!("diagnostics-router").to_owned();
    let mut line = match &report.outcome {
        MappingOutcome::Mapped(mapping) => ok_line(
            title,
            t!("diagnostics-router-open", protocol = mapping.protocol),
            t!("diagnostics-result-open"),
        ),
        MappingOutcome::ExternalOnly { protocol, .. } => failed_line(
            title,
            t!("diagnostics-router-only-external", protocol = protocol),
            t!("diagnostics-result-failure"),
        ),
        MappingOutcome::NoResponse => failed_line(
            title,
            t!("diagnostics-router-without-response").to_owned(),
            t!("diagnostics-result-without-response"),
        ),
        MappingOutcome::Refused(_) => failed_line(
            title,
            t!("diagnostics-router-rejected").to_owned(),
            t!("diagnostics-result-failure"),
        ),
        MappingOutcome::NoGateway(_) => neutral_line(
            title,
            t!("diagnostics-router-without-gateway").to_owned(),
            t!("diagnostics-result-not-tried"),
        ),
    };
    line.detail = match &report.outcome {
        MappingOutcome::ExternalOnly { error, .. }
        | MappingOutcome::Refused(error)
        | MappingOutcome::NoGateway(error) => Some(scrub_addresses(error)),
        MappingOutcome::Mapped(_) | MappingOutcome::NoResponse => None,
    };
    line.address = match &report.outcome {
        MappingOutcome::Mapped(mapping) => Some(mapping.external.to_string()),
        MappingOutcome::ExternalOnly { external, .. } => Some(external.to_string()),
        _ => None,
    };
    line
}

pub(super) fn server_host(app: &App) -> String {
    app.account
        .as_ref()
        .map(|account| account.host())
        .unwrap_or_else(|| t!("diagnostics-anon-server").to_owned())
}

pub(super) fn relay_line(
    app: &App,
    path: Option<Path>,
    rtt_ms: Option<f64>,
    unavailable: Option<&str>,
    remote: Option<SocketAddr>,
) -> Line {
    let title = t!("diagnostics-relay-host", host = server_host(app));
    let mut line = match (unavailable, path) {
        (Some(reason), _) => {
            let mut line = failed_line(
                title,
                t!("diagnostics-relay-unavailable").to_owned(),
                t!("diagnostics-result-not-available"),
            );
            line.detail = Some(scrub_addresses(reason));
            line
        }
        (None, Some(Path::Relayed)) => ok_line(
            title,
            match rtt_ms {
                Some(rtt) => t!("diagnostics-relay-in-usage-rtt", rtt = stats::ms(rtt)),
                None => t!("diagnostics-relay-in-usage").to_owned(),
            },
            t!("diagnostics-result-in-usage"),
        ),
        (None, Some(Path::Direct)) => neutral_line(
            title,
            t!("diagnostics-relay-fallback").to_owned(),
            t!("diagnostics-result-not-ago-missing"),
        ),
        (None, None) => neutral_line(
            title,
            t!("diagnostics-relay-wait").to_owned(),
            t!("diagnostics-result-waiting"),
        ),
    };
    if path == Some(Path::Relayed) {
        line.address = remote.map(|remote| remote.to_string());
    }
    line
}

pub(super) fn relay_detail(route: &Route) -> Option<String> {
    route.relay_reason.as_deref().map(scrub_addresses)
}

pub(super) fn relay_why(route: &Route) -> Option<String> {
    route.relay_reason.as_ref()?;
    let count = |wanted: fn(&CandidateOutcome) -> bool| {
        route
            .candidates
            .iter()
            .filter(|candidate| wanted(&candidate.outcome))
            .count()
    };
    let failed = count(|outcome| matches!(outcome, CandidateOutcome::Failed(_)));
    let worked = count(|outcome| {
        matches!(
            outcome,
            CandidateOutcome::Connected | CandidateOutcome::Duplicate
        )
    });
    if failed == 0 || worked > 0 {
        return Some(t!(
            "diagnostics-reason-other",
            path = crate::logging::log_path().display().to_string()
        ));
    }
    let silent = count(|outcome| matches!(outcome, CandidateOutcome::NoResponse));
    let untried = count(|outcome| matches!(outcome, CandidateOutcome::Cancelled));
    let mut parts = Vec::new();
    if silent > 0 {
        parts.push(t!("diagnostics-reason-without-response", n = silent));
    }
    parts.push(t!("diagnostics-reason-with-error", n = failed));
    if untried > 0 {
        parts.push(t!("diagnostics-reason-without-try", n = untried));
    }
    let detail = parts.join(", ");
    Some(match route.candidates.len() {
        1 => t!("diagnostics-reason-single", detail = detail),
        total => t!("diagnostics-reason-none", total = total, detail = detail),
    })
}

pub(super) fn route_lines(
    candidates: &[CandidateReport],
    mapping: Option<&MappingReport>,
    relay: Line,
) -> Vec<Line> {
    let mut lines: Vec<Line> = candidates.iter().map(candidate_line).collect();
    lines.extend(mapping.map(router_line));
    lines.push(relay);
    lines
}

pub(super) fn guest_rtt(app: &App) -> Option<f64> {
    app.diagnostics
        .guest
        .summary
        .as_ref()
        .and_then(|summary| summary.link.as_ref())
        .map(|link| link.rtt_ms)
        .filter(|rtt| *rtt > 0.0)
        .or_else(|| {
            app.guest
                .as_ref()
                .and_then(|guest| guest.estimate.map(|estimate| estimate.rtt_ms))
        })
}

pub(super) fn guest_lines(app: &App) -> Vec<Line> {
    let side = &app.diagnostics.guest;
    let relay = relay_line(
        app,
        side.route.path,
        guest_rtt(app),
        side.relay_unavailable.as_deref(),
        side.route.remote,
    );
    route_lines(&side.route.candidates, side.mapping.as_ref(), relay)
}
