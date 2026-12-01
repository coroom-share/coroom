use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub generation: u64,
    pub kind: ReportKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReportKind {
    Progress(Progress),
    Paused(Progress),
    Held(Progress),
    Resumed,
    Finished(Result<(), Failure>),
}

impl Report {
    pub fn apply(self, updater: &mut Updater) -> Vec<Command> {
        let generation = self.generation;
        match self.kind {
            ReportKind::Progress(progress) => updater.progress(generation, progress),
            ReportKind::Paused(progress) => updater.paused(generation, progress),
            ReportKind::Held(progress) => updater.held(generation, progress),
            ReportKind::Resumed => updater.resumed(generation),
            ReportKind::Finished(result) => return updater.finished(generation, result),
        }
        Vec::new()
    }
}

#[derive(Debug, Default)]
pub struct Worker {
    running: Mutex<Option<Arc<DownloadControl>>>,
    current: Arc<AtomicU64>,
    jobs: Mutex<Option<std::sync::mpsc::Sender<Job>>>,
    room: Mutex<Option<RoomGuard>>,
}

pub(crate) type Job = Box<dyn FnOnce() + Send>;

impl Worker {
    pub fn execute(
        &self,
        command: Command,
        channel: Channel,
        report: impl Fn(Report) + Send + Sync + 'static,
    ) {
        match command {
            Command::Download {
                release,
                generation,
            } => {
                let control = Arc::new(DownloadControl::new());
                let previous = self
                    .running
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .replace(Arc::clone(&control));
                if let Some(previous) = previous {
                    previous.pause();
                }
                self.current.store(generation, Ordering::Release);
                let current = Arc::clone(&self.current);
                self.queue(Box::new(move || {
                    let live = || current.load(Ordering::Acquire) == generation;
                    if !live() {
                        return;
                    }
                    let forward = |kind: ReportKind| {
                        if live() {
                            report(Report { generation, kind });
                        }
                    };
                    let end = run_job(&release, channel, &control, &forward);
                    forward(end);
                }));
            }
            Command::Pause => self.pause(),
            Command::Discard => {
                self.pause();
                self.current.store(0, Ordering::Release);
                if channel == Channel::Package(Package::WindowsZip) {
                    self.queue(Box::new(discard_downloads));
                }
            }
            Command::Restart => request_restart(),
        }
    }

    pub fn set_room_open(&self, open: bool) {
        let mut room = self.room.lock().unwrap_or_else(PoisonError::into_inner);
        if room.is_some() == open {
            return;
        }
        *room = open.then(RoomGuard::hold);
    }

    fn queue(&self, job: Job) {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        let job = match jobs.as_ref() {
            Some(sender) => match sender.send(job) {
                Ok(()) => return,
                Err(std::sync::mpsc::SendError(job)) => job,
            },
            None => job,
        };
        let (sender, receiver) = std::sync::mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("coroom-new-version".to_owned())
            .spawn(move || {
                for job in receiver {
                    job();
                }
            });
        match spawned {
            Ok(_) => {
                let _ = sender.send(job);
                *jobs = Some(sender);
            }
            Err(err) => tracing::warn!(error = %err, "the new version thread did not start"),
        }
    }

    fn pause(&self) {
        if let Some(control) = self
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            control.pause();
        }
    }
}

pub(crate) fn discard_downloads() {
    let downloads = downloads_dir();
    if let Some(_lock) = locks::try_exclusive(&downloads.join(locks::DOWNLOAD))
        && let Ok(entries) = std::fs::read_dir(&downloads)
    {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("coroom-") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    if let Some(dir) = exe_dir()
        && let Some(_lock) = locks::try_exclusive(&dir.join(locks::INSTALL))
    {
        zip::discard_staged(&dir);
    }
}
