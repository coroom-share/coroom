use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use super::Server;
use crate::config::Registration;
use crate::{ServerError, ServerState, http3, probe, quota, tcp};

const PURGE_PERIOD: Duration = Duration::from_secs(3600);

async fn announce(state: &ServerState) {
    let config = &state.config;
    match state.db.has_admin().await {
        Ok(false) => {
            let port = state.public_tcp_port();
            let host = if port == 443 {
                config.public_host.clone()
            } else {
                format!("{}:{port}", config.public_host)
            };
            info!("no administrator yet: open https://{host}/admin to create one");
        }
        Ok(true) => {}
        Err(err) => warn!(error = %err, "could not read the database"),
    }
    if config.registration == Registration::Admin {
        info!("COROOM_REGISTRATION=admin: only the administrator creates users");
    }
}

fn maintenance(state: &ServerState, mut stop: watch::Receiver<bool>) -> JoinHandle<()> {
    let quota = Arc::clone(&state.quota);
    let db = state.db.clone();
    tokio::spawn(async move {
        let mut flush = tokio::time::interval(quota::FLUSH_PERIOD);
        let mut purge = tokio::time::interval(PURGE_PERIOD);
        loop {
            tokio::select! {
                _ = flush.tick() => quota.flush().await,
                _ = purge.tick() => {
                    if let Err(err) = db.purge_expired().await {
                        warn!(error = %err, "could not delete the expired sessions");
                    }
                }
                _ = stop.changed() => break,
            }
        }
    })
}

impl Server {
    pub async fn run<F>(self, shutdown: F) -> Result<(), ServerError>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let state = Arc::clone(&self.state);
        let config = &state.config;
        info!(
            udp = %self.udp_addr,
            tcp = %self.tcp_addr,
            tls_mode = %config.tls_mode,
            tcp_tls = !config.tcp_plain,
            registration = %config.registration,
            fingerprint = %state.certs.fingerprint(),
            "coroom-server listening (HTTP/3, signaling and relay over UDP; HTTP/2 and HTTP/1.1 \
             over TCP)"
        );
        announce(&state).await;

        let (stop_tx, stop_rx) = watch::channel(false);
        let trigger = tokio::spawn(async move {
            shutdown.await;
            info!("shutting down");
            let _ = stop_tx.send(true);
        });
        let background = [
            tokio::spawn(Arc::clone(&state.hub).watch_quota(self.quota_cuts)),
            maintenance(&state, stop_rx.clone()),
            tokio::spawn(probe::run(
                Arc::clone(&state.udp),
                config.public_host.clone(),
                state.public_udp_port(),
                Arc::clone(&state.certs),
                stop_rx.clone(),
            )),
        ];

        let tcp_addr = self.tcp_addr;
        let (_, tcp_result) = tokio::join!(
            http3::serve(self.endpoint, Arc::clone(&state), stop_rx.clone()),
            tcp::serve(
                self.listener,
                self.acceptor,
                state.public_udp_port(),
                Arc::clone(&state),
                stop_rx
            ),
        );
        trigger.abort();
        for task in background {
            task.abort();
        }
        state.quota.flush().await;
        state.db.close().await;
        tcp_result.map_err(|err| ServerError::io("serve TCP on", tcp_addr, err))?;
        info!("server stopped");
        Ok(())
    }
}
