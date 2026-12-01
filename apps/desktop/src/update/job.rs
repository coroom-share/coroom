use super::*;

pub(crate) fn run_job(
    release: &Release,
    channel: Channel,
    control: &DownloadControl,
    forward: &dyn Fn(ReportKind),
) -> ReportKind {
    let downloads = downloads_dir();
    let Some(_download) = locks::try_exclusive(&downloads.join(locks::DOWNLOAD)) else {
        return ReportKind::Finished(Err(Failure::Later));
    };
    let room = downloads.join(locks::ROOM);
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            return ReportKind::Finished(Err(Failure::Failed(UpdateError::Other(format!(
                "could not prepare the download: {err}"
            )))));
        }
    };
    let last = std::cell::Cell::new(Progress::default());
    let track = |kind: ReportKind| {
        if let ReportKind::Progress(progress) = &kind {
            last.set(*progress);
        }
        forward(kind);
    };
    loop {
        if locks::held_elsewhere(&room) {
            forward(ReportKind::Held(last.get()));
            while locks::held_elsewhere(&room) {
                if control.is_paused() {
                    return ReportKind::Paused(last.get());
                }
                let _ = runtime.block_on(tokio::time::timeout(ROOM_POLL, control.wait_paused()));
            }
            if control.is_paused() {
                return ReportKind::Paused(last.get());
            }
            forward(ReportKind::Resumed);
        }
        let attempt = DownloadControl::new();
        let stop = DownloadControl::new();
        let held = AtomicBool::new(false);
        let end = std::thread::scope(|scope| {
            scope.spawn(|| {
                let Ok(watch) = tokio::runtime::Builder::new_current_thread()
                    .enable_time()
                    .build()
                else {
                    return;
                };
                loop {
                    let tick = watch.block_on(async {
                        tokio::select! {
                            () = control.wait_paused() => Some(true),
                            () = stop.wait_paused() => Some(false),
                            () = tokio::time::sleep(ROOM_POLL) => None,
                        }
                    });
                    match tick {
                        Some(true) => {
                            attempt.pause();
                            return;
                        }
                        Some(false) => return,
                        None if locks::held_elsewhere(&room) => {
                            held.store(true, Ordering::Release);
                            attempt.pause();
                            return;
                        }
                        None => {}
                    }
                }
            });
            let end = run_download(release, channel, &attempt, &track);
            stop.pause();
            end
        });
        match end {
            ReportKind::Paused(progress)
                if held.load(Ordering::Acquire) && !control.is_paused() =>
            {
                last.set(progress);
            }
            end => return end,
        }
    }
}

pub(crate) fn run_download(
    release: &Release,
    channel: Channel,
    control: &DownloadControl,
    report: &dyn Fn(ReportKind),
) -> ReportKind {
    match channel {
        Channel::Package(Package::WindowsZip) => zip::download_and_stage(release, control, report),
        #[cfg(target_os = "linux")]
        Channel::Flatpak => flatpak::update(control, report),
        _ => ReportKind::Finished(Err(Failure::Failed(UpdateError::Other(
            "this copy does not update itself".to_owned(),
        )))),
    }
}
