use super::*;

pub(super) fn route_label(path: Path) -> &'static str {
    match path {
        Path::Direct => t!("room-direct"),
        Path::Relayed => t!("room-relay"),
    }
}

pub fn short_relay_reason(reason: &str) -> &'static str {
    if reason.contains("CGNAT") {
        t!("room-relay-cgnat")
    } else if reason.contains("local network") {
        t!("room-relay-network-local")
    } else if reason.contains("announced no") {
        t!("room-relay-without-addresses")
    } else if reason.contains("requested") {
        t!("room-relay-forced")
    } else {
        t!("room-relay-direct-failure")
    }
}

pub(super) fn loss(summary: &LatencySummary) -> Option<String> {
    let link = summary.link.as_ref()?;
    (link.loss_percent >= 1.0).then(|| {
        t!(
            "room-loss-value",
            value = stats::number(link.loss_percent, 0)
        )
    })
}

pub fn pill(state: &State, now: Instant) -> Pill {
    if let Some(reconnecting) = &state.reconnecting {
        let wait = reconnecting.at.saturating_duration_since(now);
        return Pill {
            tone: None,
            reconnecting: true,
            lead: t!("room-reconnecting").to_owned(),
            route: None,
            relayed: false,
            reason: (!wait.is_zero()).then(|| {
                t!(
                    "room-seconds",
                    secs = format!("{:.0}", wait.as_secs_f64().ceil())
                )
            }),
        };
    }
    let route = state.path.map(|path| route_label(path).to_owned());
    let relayed = state.path == Some(Path::Relayed);
    if state.video_stalled {
        return Pill {
            tone: Some(Tone::Warning),
            reconnecting: true,
            lead: t!("room-video-stalled").to_owned(),
            route,
            relayed,
            reason: Some(t!("room-video-recovering").to_owned()),
        };
    }
    let relay_reason = || {
        relayed.then(|| {
            state
                .relay_reason
                .as_deref()
                .map_or(t!("room-relay-direct-failure"), short_relay_reason)
                .to_owned()
        })
    };
    let (Some(rtt), Some(stats)) = (state.rtt_ms(), state.stats.as_ref()) else {
        return Pill {
            tone: None,
            reconnecting: false,
            lead: if route.is_some() {
                t!("room-measuring-short").to_owned()
            } else {
                t!("room-connecting").to_owned()
            },
            route,
            relayed,
            reason: relay_reason(),
        };
    };
    let (lead, level) = stats::latency(rtt);
    let reason = if level == QualityLevel::Poor {
        loss(&stats.summary).or_else(relay_reason)
    } else {
        relay_reason()
    };
    Pill {
        tone: Some(quality_tone(level)),
        reconnecting: false,
        lead,
        route,
        relayed,
        reason,
    }
}
