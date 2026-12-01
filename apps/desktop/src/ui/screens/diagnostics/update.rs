use super::*;

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Open => {
            let state = &mut app.diagnostics;
            state.open = true;
            if state.doctor.is_none() {
                if let Some(lines) = app.settings_page.doctor.loaded() {
                    state.doctor = Some(lines.clone());
                } else if !state.doctor_pending && !app.settings_page.doctor.is_loading() {
                    state.doctor_pending = true;
                    return vec![Effect::RunDoctor];
                }
            }
            refresh_doctor_text(app);
            Vec::new()
        }
        Msg::Close => {
            app.diagnostics.open = false;
            Vec::new()
        }
        Msg::Retry => {
            if side(app) == Side::Guest && app.diagnostics.guest.reconnecting.is_none() {
                vec![Effect::Reconnect]
            } else {
                Vec::new()
            }
        }
        Msg::CopyReport => {
            let text = report(app);
            app.toast(Tone::Success, t!("diagnostics-report-copied"));
            vec![Effect::Copy(text)]
        }
        Msg::Percentile(percentile) => {
            app.diagnostics.percentile = percentile;
            Vec::new()
        }
    }
}

pub fn on_event(app: &mut App, event: &Event) {
    let now = app.now;
    let state = &mut app.diagnostics;
    match event {
        Event::Doctor(lines) => {
            state.doctor = Some(lines.clone());
            state.doctor_pending = false;
            refresh_doctor_text(app);
        }
        Event::GuestStarted(_) | Event::GuestEnded(_) => state.guest = GuestSide::default(),
        Event::HostStarted(_) | Event::HostEnded(_) => state.host = HostSide::default(),
        Event::GuestStats(stats) => state.guest.summary = Some(stats.summary.clone()),
        Event::HostGuests(statuses, _) => state.host.statuses = statuses.clone(),
        Event::Guest(event) => guest_event(&mut state.guest, event, now),
        Event::Host(event) => host_event(&mut state.host, event, now),
        _ => {}
    }
}

pub(super) fn guest_event(side: &mut GuestSide, event: &SessionEvent, now: Instant) {
    match event {
        SessionEvent::Connected { path, remote } => {
            side.route.path = Some(*path);
            side.route.remote = Some(*remote);
            side.reconnecting = None;
        }
        SessionEvent::Candidates {
            candidates,
            relay_reason,
            ..
        } => {
            log_route(candidates, relay_reason.as_deref());
            side.route.candidates = candidates.clone();
            side.route.relay_reason = relay_reason.clone();
            side.route.tried_at = Some(now);
        }
        SessionEvent::PortMapping { report } => {
            log_mapping(report);
            side.mapping = Some(report.clone());
        }
        SessionEvent::LinkProbe {
            kbps, lost, sent, ..
        } => {
            side.route.probe = Some(Probe {
                kbps: *kbps,
                lost: *lost,
                sent: *sent,
            });
        }
        SessionEvent::Reconnecting {
            attempt,
            of,
            reason,
            ..
        } => {
            side.reconnecting = Some(Reconnecting {
                attempt: *attempt,
                of: *of,
                reason: reason.clone(),
            });
        }
        SessionEvent::Reconnected { path } => {
            side.reconnecting = None;
            side.route.path = Some(*path);
        }
        SessionEvent::RelayUnavailable(reason) => {
            side.relay_unavailable = Some(crate::remote::relay_text(reason));
        }
        _ => {}
    }
}

pub(super) fn host_event(side: &mut HostSide, event: &SessionEvent, now: Instant) {
    match event {
        SessionEvent::Candidates {
            guest: Some(guest),
            candidates,
            relay_reason,
        } => {
            log_route(candidates, relay_reason.as_deref());
            let route = side.routes.entry(*guest).or_default();
            route.candidates = candidates.clone();
            route.relay_reason = relay_reason.clone();
            route.tried_at = Some(now);
        }
        SessionEvent::GuestConnected {
            guest,
            path,
            remote,
        } => {
            let route = side.routes.entry(*guest).or_default();
            route.path = Some(*path);
            route.remote = Some(*remote);
        }
        SessionEvent::LinkProbe {
            guest: Some(guest),
            kbps,
            lost,
            sent,
        } => {
            side.routes.entry(*guest).or_default().probe = Some(Probe {
                kbps: *kbps,
                lost: *lost,
                sent: *sent,
            });
        }
        SessionEvent::GuestLeft { guest, .. } => {
            side.routes.remove(guest);
            side.statuses.retain(|status| status.guest != *guest);
        }
        SessionEvent::PortMapping { report } => {
            log_mapping(report);
            side.mapping = Some(report.clone());
        }
        SessionEvent::RelayUnavailable(reason) => {
            side.relay_unavailable = Some(crate::remote::relay_text(reason));
        }
        _ => {}
    }
}

fn log_route(candidates: &[CandidateReport], relay_reason: Option<&str>) {
    for candidate in candidates {
        if let CandidateOutcome::Failed(err) = &candidate.outcome {
            tracing::warn!(error = %err, "direct address failed");
        }
    }
    if let Some(reason) = relay_reason {
        tracing::warn!(%reason, "using the relay");
    }
}

fn log_mapping(report: &MappingReport) {
    if let MappingOutcome::ExternalOnly { error, .. }
    | MappingOutcome::Refused(error)
    | MappingOutcome::NoGateway(error) = &report.outcome
    {
        tracing::warn!(%error, "the router did not open a port");
    }
}
