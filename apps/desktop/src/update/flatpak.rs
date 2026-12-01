use std::collections::HashMap;
use std::time::Duration;

use ashpd::flatpak::update_monitor::UpdateStatus;
use ashpd::flatpak::{Flatpak, SpawnFlags, SpawnOptions};
use futures_util::StreamExt;

use super::{DownloadControl, Failure, Progress, ReportKind, UpdateError};

const CALL_TIMEOUT: Duration = Duration::from_secs(30);

const STALL_TIMEOUT: Duration = Duration::from_secs(5 * 60);

fn portal_error(err: impl std::fmt::Display) -> ReportKind {
    ReportKind::Finished(Err(Failure::Failed(UpdateError::Other(format!(
        "the Flatpak portal did not answer: {err}"
    )))))
}

async fn timed<T, E: std::fmt::Display>(
    call: impl std::future::Future<Output = Result<T, E>>,
) -> Result<T, ReportKind> {
    match tokio::time::timeout(CALL_TIMEOUT, call).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(err)) => Err(portal_error(err)),
        Err(_) => Err(portal_error("did not answer in time")),
    }
}

pub fn without_repository(error_name: Option<&str>, message: Option<&str>) -> bool {
    error_name.is_some_and(|name| name.ends_with(".RemoteNotFound"))
        || message.is_some_and(|message| message.contains("disabled remote"))
}

pub fn update(control: &DownloadControl, report: &dyn Fn(ReportKind)) -> ReportKind {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => return portal_error(err),
    };
    runtime.block_on(async {
        let proxy = match timed(Flatpak::new()).await {
            Ok(proxy) => proxy,
            Err(end) => return end,
        };
        let monitor = match timed(proxy.create_update_monitor(Default::default())).await {
            Ok(monitor) => monitor,
            Err(end) => return end,
        };
        let end = watch(&monitor, control, report).await;
        let _ = tokio::time::timeout(CALL_TIMEOUT, monitor.close()).await;
        end
    })
}

async fn watch(
    monitor: &ashpd::flatpak::update_monitor::UpdateMonitor,
    control: &DownloadControl,
    report: &dyn Fn(ReportKind),
) -> ReportKind {
    let mut stream = match timed(monitor.receive_progress()).await {
        Ok(stream) => Box::pin(stream),
        Err(end) => return end,
    };
    if let Err(end) = timed(monitor.update(None, Default::default())).await {
        return end;
    }
    let mut last = Progress::default();
    loop {
        tokio::select! {
            () = control.wait_paused() => return ReportKind::Paused(last),
            progress = tokio::time::timeout(STALL_TIMEOUT, stream.next()) => {
                let progress = match progress {
                    Err(_) => return ReportKind::Finished(Err(Failure::Failed(UpdateError::Other(
                        "the Flatpak portal stopped reporting on the install".to_owned(),
                    )))),
                    Ok(None) => return portal_error("the monitor was closed"),
                    Ok(Some(progress)) => progress,
                };
                match progress.status() {
                    Some(UpdateStatus::Done) => return ReportKind::Finished(Ok(())),
                    Some(UpdateStatus::Empty) => {
                        return ReportKind::Finished(Err(Failure::Later));
                    }
                    Some(UpdateStatus::Failed) => {
                        if without_repository(progress.error(), progress.error_message()) {
                            return ReportKind::Finished(Err(Failure::Unsupported));
                        }
                        let why = progress
                            .error_message()
                            .or(progress.error())
                            .unwrap_or("no reason");
                        return ReportKind::Finished(Err(Failure::Failed(UpdateError::Install(
                            format!("Flatpak could not install it: {why}"),
                        ))));
                    }
                    Some(UpdateStatus::Running) | None => {
                        let ops = progress.n_ops().unwrap_or(1).max(1) as f32;
                        let op = progress.op().unwrap_or(0) as f32;
                        let part = progress.progress().unwrap_or(0) as f32 / 100.0;
                        last = Progress {
                            fraction: ((op + part) / ops).clamp(0.0, 1.0),
                            total_bytes: None,
                        };
                        report(ReportKind::Progress(last));
                    }
                }
            }
        }
    }
}

pub fn spawn(latest: bool) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())?;
    runtime.block_on(async {
        let proxy = tokio::time::timeout(CALL_TIMEOUT, Flatpak::new())
            .await
            .map_err(|_| "the Flatpak portal did not answer in time".to_owned())?
            .map_err(|err| format!("the Flatpak portal did not answer: {err}"))?;
        let exe = std::env::current_exe().map_err(|err| err.to_string())?;
        let cwd = std::env::current_dir().unwrap_or_else(|_| "/".into());
        let flags = if latest {
            SpawnFlags::LatestVersion.into()
        } else {
            Default::default()
        };
        tokio::time::timeout(
            CALL_TIMEOUT,
            proxy.spawn(
                cwd,
                &[exe],
                HashMap::<u32, std::os::fd::OwnedFd>::new(),
                HashMap::new(),
                flags,
                SpawnOptions::default(),
            ),
        )
        .await
        .map_err(|_| "the Flatpak portal did not answer in time".to_owned())?
        .map(|_| ())
        .map_err(|err| format!("the Flatpak portal did not open the new version: {err}"))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_missing_repository_only_announces() {
        assert!(super::without_repository(
            Some("org.freedesktop.Flatpak.Error.RemoteNotFound"),
            None
        ));
        assert!(super::without_repository(
            None,
            Some("Can't pull from disabled remote 'coroom-origin'")
        ));
        assert!(!super::without_repository(
            Some("org.freedesktop.DBus.Error.Failed"),
            Some("Could not resolve hostname")
        ));
    }
}
