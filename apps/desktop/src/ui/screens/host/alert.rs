use super::*;
use coroom_session::remote::Trouble;

pub const NOTIFY_AFTER: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAlert {
    ServerLost,
    ServerUnreachable,
    EncoderStopped,
    EncoderFailed,
}

impl HostAlert {
    pub fn text(self) -> &'static str {
        match self {
            HostAlert::ServerLost => t!("notice-server-lost"),
            HostAlert::ServerUnreachable => t!("notice-server-unreachable"),
            HostAlert::EncoderStopped => t!("notice-encoder-stopped"),
            HostAlert::EncoderFailed => t!("notice-encoder-failed"),
        }
    }

    pub fn action(self) -> Option<(&'static str, Message)> {
        match self {
            HostAlert::ServerUnreachable => Some((t!("host-close-room"), on(Msg::Stop))),
            HostAlert::EncoderFailed => {
                Some((t!("notice-choose-automatic"), on(Msg::AutomaticEncoder)))
            }
            HostAlert::ServerLost | HostAlert::EncoderStopped => None,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            HostAlert::ServerUnreachable | HostAlert::EncoderFailed => Tone::Error,
            HostAlert::ServerLost | HostAlert::EncoderStopped => Tone::Warning,
        }
    }

    pub fn encoder(self) -> bool {
        matches!(self, HostAlert::EncoderStopped | HostAlert::EncoderFailed)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Alerting {
    pub alert: Option<HostAlert>,
    pub since: Option<Instant>,
    pub notified: bool,
    pub held_since: Option<Instant>,
}

pub fn raise(app: &mut App, alert: HostAlert) {
    let now = app.now;
    let alerting = &mut app.host.alerting;
    if alerting.alert == Some(alert) {
        return;
    }
    alerting.since.get_or_insert(now);
    alerting.notified = false;
    alerting.alert = Some(alert);
    if alert.encoder() && app.host.motion.live_since.is_some() {
        alerting.held_since.get_or_insert(now);
    }
}

pub fn clear(app: &mut App, encoder: bool) {
    let now = app.now;
    let alerting = &mut app.host.alerting;
    if alerting
        .alert
        .is_some_and(|alert| alert.encoder() == encoder)
    {
        *alerting = Alerting {
            held_since: alerting.held_since,
            ..Alerting::default()
        };
    }
    if encoder
        && let Some(held) = app.host.alerting.held_since.take()
        && let Some(live) = app.host.motion.live_since.as_mut()
    {
        *live += now.saturating_duration_since(held);
    }
}

pub fn on_trouble(app: &mut App, trouble: &Trouble, active: bool) {
    let alert = match trouble {
        Trouble::ServerLost => HostAlert::ServerLost,
        Trouble::ServerUnreachable => HostAlert::ServerUnreachable,
        Trouble::EncoderStopped => HostAlert::EncoderStopped,
        Trouble::EncoderFailed => HostAlert::EncoderFailed,
        _ => return,
    };
    if active {
        raise(app, alert);
    } else if app.host.alerting.alert == Some(alert) {
        clear(app, alert.encoder());
    }
}

pub fn alert_tick(app: &mut App) -> Vec<Effect> {
    let now = app.now;
    let alerting = &mut app.host.alerting;
    match (alerting.alert, alerting.since) {
        (Some(alert), Some(since))
            if !alerting.notified && now.saturating_duration_since(since) >= NOTIFY_AFTER =>
        {
            alerting.notified = true;
            vec![Effect::RoomNotify(alert.text().to_owned())]
        }
        _ => Vec::new(),
    }
}

pub fn alert_deadline(app: &App) -> Option<Instant> {
    let alerting = &app.host.alerting;
    alerting.alert?;
    (!alerting.notified)
        .then_some(alerting.since? + NOTIFY_AFTER)
        .filter(|at| *at > app.now)
}

pub fn held(app: &App) -> bool {
    app.host.alerting.held_since.is_some()
}

pub fn live_seconds(app: &App) -> Option<u64> {
    let since = app.host.motion.live_since?;
    let until = app.host.alerting.held_since.unwrap_or(app.now);
    Some(until.saturating_duration_since(since).as_secs())
}

pub(super) fn use_automatic_encoder(app: &mut App) -> Vec<Effect> {
    app.settings.video.encoder = EncoderChoice::Auto;
    raise(app, HostAlert::EncoderStopped);
    vec![Effect::SetEncoding, Effect::SaveSettings]
}

pub(super) fn alert_banner<'a>(app: &App) -> Option<Element<'a, Message>> {
    let alert = app.host.alerting.alert?;
    Some(ui::banner(alert.tone(), alert.text(), alert.action()))
}
