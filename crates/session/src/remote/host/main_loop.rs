use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use coroom_transport::nat::MappingReport;
use coroom_transport::signal::SignalClient;
use tokio::sync::{mpsc, oneshot};

use super::restart::restart_encoder;
use super::room::Room;
use super::server_loss::{ServerLoss, lost, retry};
use super::stall::{CAPTURE_STALL, CaptureStall};
use crate::SessionError;
use crate::remote::SessionWarning;
use crate::remote::{Command, SessionEvent, lock, mapping_report};

pub(super) async fn main_loop(
    room: &mut Room,
    signal: &mut SignalClient,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    mut mapping_rx: Option<oneshot::Receiver<MappingReport>>,
    observed: std::net::SocketAddr,
) -> Result<(), SessionError> {
    let ctx = std::sync::Arc::clone(&room.ctx);
    let core = &ctx.core;
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    let mut stall = CaptureStall::default();
    let mut loss: Option<ServerLoss> = None;
    loop {
        tokio::select! {
            report = mapping_report(&mut mapping_rx) => {
                mapping_rx = None;
                if let Some(report) = report {
                    room.announce_mapping(&report, observed).await?;
                }
            }
            message = signal.next_event(), if loss.is_none() => match message {
                Ok(Some(message)) => room.on_signal(message).await?,
                Ok(None) => loss = Some(lost(&ctx, "the server closed the signalling")),
                Err(err) => loss = Some(lost(&ctx, &err.to_string())),
            },
            command = commands.recv() => {
                if let Some(result) = room.on_command(command).await {
                    return result;
                }
            }
            _ = tick.tick() => {
                if core.shared.stopping() {
                    return Ok(());
                }
                if core.shared.take_source_lost() {
                    core.emit(SessionEvent::SourceLost);
                }
                ctx.announce_sharing();
                lock(&core.images.vault).expire(Instant::now());
                if let Some(state) = loss.as_mut()
                    && retry(state, room, signal).await
                {
                    loss = None;
                }
                if let Some(why) = ctx.encode.take_failure() {
                    tokio::spawn(restart_encoder(std::sync::Arc::clone(&ctx), why));
                }
                let captured = core.shared.counters.captured.load(Ordering::Relaxed);
                if stall.check(captured, core.shared.sharing(), Instant::now()) {
                    core.warn(SessionWarning::CaptureStalled {
                        secs: CAPTURE_STALL.as_secs(),
                    });
                }
            }
        }
        room.check_moved();
    }
}
