use super::*;

pub(super) const PANEL_WIDTH: f32 = 860.0;

pub(super) const GUEST_SEAT: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Percentile {
    #[default]
    P50,
    P95,
}

impl Percentile {
    pub(super) fn label(self) -> &'static str {
        match self {
            Percentile::P50 => "p50",
            Percentile::P95 => "p95",
        }
    }

    pub(super) fn of_span(self, span: &SpanStats) -> u64 {
        match self {
            Percentile::P50 => span.p50_us,
            Percentile::P95 => span.p95_us,
        }
    }

    pub(super) fn of_input(self, input: &InputLatency) -> u64 {
        match self {
            Percentile::P50 => input.p50_us,
            Percentile::P95 => input.p95_us,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probe {
    pub kbps: u32,
    pub lost: u16,
    pub sent: u16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    pub path: Option<Path>,
    pub remote: Option<SocketAddr>,
    pub candidates: Vec<CandidateReport>,
    pub relay_reason: Option<String>,
    pub tried_at: Option<Instant>,
    pub probe: Option<Probe>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconnecting {
    pub attempt: u32,
    pub of: u32,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuestSide {
    pub route: Route,
    pub mapping: Option<MappingReport>,
    pub reconnecting: Option<Reconnecting>,
    pub relay_unavailable: Option<String>,
    pub summary: Option<LatencySummary>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HostSide {
    pub mapping: Option<MappingReport>,
    pub relay_unavailable: Option<String>,
    pub routes: BTreeMap<GuestId, Route>,
    pub statuses: Vec<GuestStatus>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub open: bool,
    pub percentile: Percentile,
    pub doctor: Option<Vec<String>>,
    pub doctor_text: Option<String>,
    pub doctor_pending: bool,
    pub guest: GuestSide,
    pub host: HostSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    Open,
    Close,
    Retry,
    CopyReport,
    Percentile(Percentile),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Guest,
    Host,
    Lobby,
}

pub(super) fn side(app: &App) -> Side {
    if app.guest.as_ref().is_some_and(|guest| !guest.probe) {
        Side::Guest
    } else if app.host.is_open() {
        Side::Host
    } else {
        Side::Lobby
    }
}
