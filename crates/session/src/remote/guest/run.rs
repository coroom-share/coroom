use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_transport::crypto::KeyPackageBundle;
use coroom_transport::signal::SignalClient;
use coroom_transport::{Endpoint, EndpointOptions};
use tokio::sync::mpsc;

use super::super::{Command, Core, RemoteConfig, lock, start_port_mapping, watch_port_mapping};
use super::join::{announce_candidates, connect_signal, join};
use super::lifecycle::Exit;
use super::room::Room;
use super::{DISCONNECT_GRACE, FrameQueue, network};
use crate::SessionError;
use crate::loopback::DecodeControl;
use crate::stats::{LinkCounters, StatsWindow};

pub(super) async fn run_guest(
    core: Arc<Core>,
    config: RemoteConfig,
    code: String,
    frames: FrameQueue,
    decode: Arc<DecodeControl>,
    commands: &mut mpsc::UnboundedReceiver<Command>,
) -> Result<Exit, SessionError> {
    let endpoint = Endpoint::bind(&core.identity, config.bind, EndpointOptions::default())
        .map_err(network("could not open the UDP socket"))?;
    let mapping = watch_port_mapping(&core, start_port_mapping(&config, &endpoint));
    let mut signal = connect_signal(&config, &endpoint).await?;
    let (key_package, bundle) = KeyPackageBundle::generate(&core.identity)
        .map_err(|err| SessionError::Crypto(err.to_string()))?;
    let (host_pk, mut backlog) = join(&core, &mut signal, code.clone(), key_package).await?;
    endpoint.admit(host_pk);
    announce_candidates(&config, &endpoint, &signal, mapping).await?;
    let (disconnected_tx, disconnected) = mpsc::unbounded_channel();
    let mut room = Room {
        core: Arc::clone(&core),
        config,
        code,
        endpoint: endpoint.clone(),
        signal: signal.sender(),
        server: signal.server_addr(),
        host_pk,
        bundle: Some(bundle),
        group: None,
        relay: None,
        relay_known: false,
        candidates: None,
        connection: None,
        extra_candidates: None,
        frames,
        decode,
        disconnected: disconnected_tx,
    };
    let mut result = Ok(Exit::Closed);
    while let Some(message) = backlog.pop_front() {
        if let Err(err) = room.on_signal(message).await {
            result = Err(err);
            break;
        }
    }
    if result.is_ok() {
        result = event_loop(&core, &mut room, &mut signal, commands, disconnected).await;
    }
    if let Some(task) = room.connection.take() {
        task.abort();
    }
    endpoint.close();
    signal.close();
    result
}

async fn event_loop(
    core: &Core,
    room: &mut Room,
    signal: &mut SignalClient,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    mut disconnected: mpsc::UnboundedReceiver<Result<(), SessionError>>,
) -> Result<Exit, SessionError> {
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    let mut lost: Option<(SessionError, Instant)> = None;
    let mut server_gone = false;
    let mut stats = StatsWindow::new(&core.shared.counters, &core.ledger);
    loop {
        tokio::select! {
            message = signal.next_event(), if !server_gone => match message {
                Ok(Some(message)) => room.on_signal(message).await?,
                Ok(None) if direct_link(core) => server_gone = server_lost("closed"),
                Err(err) if direct_link(core) => server_gone = server_lost(&err.to_string()),
                Ok(None) => {
                    return Err(SessionError::Network("the server closed signaling".into()));
                }
                Err(err) => return Err(network("signaling")(err)),
            },
            command = commands.recv() => match command {
                Some(Command::Close) | None => return Ok(Exit::Closed),
                Some(Command::Reconnect) => return Ok(Exit::Reconnect),
                Some(_) => {}
            },
            Some(end) = disconnected.recv() => match end {
                Ok(()) => return Ok(Exit::Closed),
                Err(err) => lost = Some((err, Instant::now() + DISCONNECT_GRACE)),
            },
            _ = tick.tick() => {
                if core.shared.stopping() && lost.is_none() {
                    return Ok(Exit::Closed);
                }
                if stats.due() {
                    log_stats(core, &mut stats);
                }
                if core.guest_input.take_unplugged() {
                    core.trouble(crate::remote::Trouble::ControllerDisconnected, true);
                }
                if let Some((err, deadline)) = &lost
                    && Instant::now() >= *deadline
                {
                    return Err(err.clone());
                }
            }
        }
    }
}

fn direct_link(core: &Core) -> bool {
    let link = lock(&core.link);
    link.connection.is_some() && link.path == Some(coroom_transport::Path::Direct)
}

fn server_lost(why: &str) -> bool {
    tracing::warn!(
        reason = why,
        "signaling lost; the direct link to the host goes on"
    );
    true
}

fn log_stats(core: &Core, stats: &mut StatsWindow) {
    let link = lock(&core.link).receiver.as_ref().map(|receiver| {
        let s = receiver.stats();
        LinkCounters {
            dropped: s.dropped,
            late: s.late,
            surplus: s.surplus,
            lost_objects: s.lost_objects,
            nacks: s.nacks,
            keyframe_requests: s.keyframe_requests,
        }
    });
    if let Some(link) = link {
        let line = stats.guest_line(&core.shared.counters, &core.ledger, link);
        tracing::info!(target: "coroom::stats", "{line}");
    }
    if let Some(line) = stats.audio_line(&core.ledger) {
        tracing::info!(target: "coroom::stats", "{line}");
    }
}
