use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use tracing::debug;

use super::{Lease, Mapping, MappingReport};

const RENEW_RETRY: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub struct PortMapping {
    report: MappingReport,
    lease: Option<Lease>,
    renew: Option<tokio::task::JoinHandle<()>>,
}

impl PortMapping {
    pub(super) fn unmapped(report: MappingReport) -> Self {
        Self {
            report,
            lease: None,
            renew: None,
        }
    }

    pub(super) fn granted(report: MappingReport, lease: Lease, lifetime: Duration) -> Self {
        let renew = report
            .mapping()
            .and_then(|mapping| mapping.lifetime)
            .map(|granted| tokio::spawn(renew_loop(lease.clone(), lifetime, granted)));
        Self {
            report,
            lease: Some(lease),
            renew,
        }
    }

    pub fn report(&self) -> &MappingReport {
        &self.report
    }

    pub fn mapping(&self) -> Option<&Mapping> {
        self.report.mapping()
    }
}

impl Drop for PortMapping {
    fn drop(&mut self) {
        if let Some(renew) = self.renew.take() {
            renew.abort();
        }
        if let Some(lease) = self.lease.take() {
            let deleting = Deleting::start();
            let _ = std::thread::Builder::new()
                .name("coroom-nat-delete".into())
                .spawn(move || {
                    lease.delete_blocking();
                    drop(deleting);
                });
        }
    }
}

static DELETING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

struct Deleting;

impl Deleting {
    fn start() -> Self {
        *DELETING.0.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Deleting
    }
}

impl Drop for Deleting {
    fn drop(&mut self) {
        let mut pending = DELETING.0.lock().unwrap_or_else(PoisonError::into_inner);
        *pending = pending.saturating_sub(1);
        DELETING.1.notify_all();
    }
}

pub fn wait_for_deletions(timeout: Duration) -> bool {
    let pending = DELETING.0.lock().unwrap_or_else(PoisonError::into_inner);
    let (pending, _) = DELETING
        .1
        .wait_timeout_while(pending, timeout, |pending| *pending > 0)
        .unwrap_or_else(PoisonError::into_inner);
    *pending == 0
}

async fn renew_loop(lease: Lease, lifetime: Duration, mut granted: Duration) {
    loop {
        tokio::time::sleep(granted / 2).await;
        match lease.renew(lifetime).await {
            Ok(Some(renewed)) => granted = renewed,
            Ok(None) => return,
            Err(err) => {
                debug!(error = %err, "could not renew the router port");
                granted = (RENEW_RETRY * 2).min(granted);
            }
        }
    }
}
