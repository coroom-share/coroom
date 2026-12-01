use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_transport::PeerConnection;
use coroom_transport::media::MediaReceiver;

use super::super::super::{Core, QUALITY_PING_PERIOD, QualityLevel, SessionEvent};

pub(super) fn spawn(
    core: &Arc<Core>,
    receiver: &Arc<MediaReceiver>,
    connection: &PeerConnection,
    probe: Duration,
) -> tokio::task::JoinHandle<()> {
    let (core, receiver, connection) = (Arc::clone(core), Arc::clone(receiver), connection.clone());
    tokio::spawn(async move {
        let rtt_ms = measure_rtt(&receiver, &connection, probe).await;
        core.emit(SessionEvent::QualityEstimate {
            rtt_ms,
            level: QualityLevel::from_rtt_ms(rtt_ms),
        });
        if let Some(outcome) = receiver.last_probe()
            && let Some(kbps) = outcome.kbps()
        {
            core.emit(SessionEvent::LinkProbe {
                guest: None,
                kbps,
                lost: outcome.lost(),
                sent: outcome.sent,
            });
        }
    })
}

async fn measure_rtt(
    receiver: &MediaReceiver,
    connection: &PeerConnection,
    window: Duration,
) -> f64 {
    let deadline = Instant::now() + window;
    while Instant::now() < deadline {
        receiver.send_ping();
        tokio::time::sleep(
            QUALITY_PING_PERIOD.min(deadline.saturating_duration_since(Instant::now())),
        )
        .await;
    }
    receiver
        .clock_rtt()
        .unwrap_or_else(|| connection.rtt())
        .as_secs_f64()
        * 1000.0
}
