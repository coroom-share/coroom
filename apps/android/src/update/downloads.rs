use super::*;

impl Updates {
    pub(super) fn run(self: &Arc<Self>, commands: Vec<Command>, emit: &Emit) {
        for command in commands {
            match command {
                Command::Download {
                    release,
                    generation,
                } => self.download(release, generation, emit),
                Command::Pause => self.pause(),
                Command::Discard => {
                    self.pause();
                    self.generation.store(0, Ordering::Release);
                    if let Some(dir) = lock(&self.state).dir.clone() {
                        self.queue(Box::new(move || {
                            let _ = std::fs::remove_dir_all(dir);
                        }));
                    }
                }
                Command::Restart => {
                    let path = self.apk_path(&lock(&self.state));
                    if let Some(path) = path {
                        emit(UiEvent::UpdateInstall { path });
                    }
                }
            }
        }
    }

    pub(super) fn pause(&self) {
        if let Some(control) = lock(&self.running).take() {
            control.pause();
        }
    }

    pub(super) fn download(self: &Arc<Self>, release: Release, mine: u64, emit: &Emit) {
        let Some(dir) = lock(&self.state).dir.clone() else {
            self.finished(
                mine,
                Err(Failure::Failed(shared::UpdateError::Other(
                    "the download folder is missing".to_owned(),
                ))),
                emit,
            );
            return;
        };
        let control = Arc::new(DownloadControl::new());
        if let Some(previous) = lock(&self.running).replace(Arc::clone(&control)) {
            previous.pause();
        }
        self.generation.store(mine, Ordering::Release);
        let emit = Arc::clone(emit);
        let updates = Arc::clone(self);
        self.queue(Box::new(move || {
            let current = || updates.generation.load(Ordering::Acquire) == mine;
            if !current() {
                return;
            }
            let result = download_apk(&release, &dir, &control, &mut |progress| {
                if current() {
                    updates.progress(mine, progress, &emit);
                }
            });
            if !current() {
                return;
            }
            match result {
                Ok(Downloaded::Paused { done, total }) => {
                    updates.paused(mine, Progress::bytes(done, total), &emit);
                }
                Ok(Downloaded::Done(_)) => updates.finished(mine, Ok(()), &emit),
                Err(DownloadError::Missing) => updates.finished(mine, Err(Failure::Later), &emit),
                Err(DownloadError::Failed(err)) => {
                    updates.finished(mine, Err(Failure::Failed(err)), &emit);
                }
            }
        }));
    }

    pub fn progress(&self, generation: u64, progress: Progress, emit: &Emit) {
        let changed = {
            let mut state = lock(&self.state);
            let before = state.updater.stage().clone();
            state.updater.progress(generation, progress);
            match (&before, state.updater.stage()) {
                (Stage::Downloading(old), Stage::Downloading(new)) => {
                    old.percent() != new.percent()
                }
                _ => true,
            }
        };
        if changed {
            self.publish(emit);
        }
    }

    pub fn paused(&self, generation: u64, progress: Progress, emit: &Emit) {
        lock(&self.state).updater.paused(generation, progress);
        self.publish(emit);
    }

    pub fn finished(self: &Arc<Self>, generation: u64, result: Result<(), Failure>, emit: &Emit) {
        let commands = lock(&self.state).updater.finished(generation, result);
        self.run(commands, emit);
        self.publish(emit);
    }

    pub(super) fn queue(&self, job: Job) {
        let mut jobs = lock(&self.jobs);
        let job = match jobs.as_ref() {
            Some(sender) => match sender.send(job) {
                Ok(()) => return,
                Err(mpsc::SendError(job)) => job,
            },
            None => job,
        };
        let (sender, receiver) = mpsc::channel::<Job>();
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
            Err(err) => tracing::warn!(error = %err, "the update thread did not start"),
        }
    }
}
