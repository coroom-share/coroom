use std::io::ErrorKind;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use wayland_client::EventQueue;
use wayland_client::backend::WaylandError;

use super::device::{Shared, State};
use super::lock;

pub type Job = Box<dyn FnOnce(&Arc<Shared>) + Send>;

const RETRY: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 100_000_000,
};

pub fn spawn(queue: EventQueue<State>, state: State) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("coroom-clip".into())
        .spawn(move || {
            if let Err(err) = run(queue, state) {
                tracing::warn!(error = %err, "the clipboard lost the display");
            }
        })
}

fn run(mut queue: EventQueue<State>, mut state: State) -> Result<(), String> {
    let shared = Arc::clone(&state.shared);
    while !shared.stopped.load(Ordering::Acquire) {
        queue
            .dispatch_pending(&mut state)
            .map_err(|err| err.to_string())?;
        let jobs = std::mem::take(&mut *lock(&shared.jobs));
        for job in jobs {
            job(&shared);
        }
        let full = busy(queue.flush())?;
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let mut watched = [
            PollFd::from_borrowed_fd(guard.connection_fd(), PollFlags::IN),
            PollFd::new(&shared.wake, PollFlags::IN),
        ];
        match poll(&mut watched, full.then_some(&RETRY)) {
            Ok(_) | Err(Errno::INTR) => {}
            Err(err) => return Err(err.to_string()),
        }
        let [display, woken] = watched.map(|fd| !fd.revents().is_empty());
        if display {
            busy(guard.read().map(drop))?;
        } else {
            drop(guard);
        }
        if woken {
            let _ = rustix::io::read(&shared.wake, &mut [0; 8]);
        }
    }
    Ok(())
}

pub fn busy(done: Result<(), WaylandError>) -> Result<bool, String> {
    match done {
        Ok(()) => Ok(false),
        Err(WaylandError::Io(err)) if err.kind() == ErrorKind::WouldBlock => Ok(true),
        Err(err) => Err(err.to_string()),
    }
}

impl Shared {
    pub fn on_worker(&self, job: impl FnOnce(&Arc<Self>) + Send + 'static) {
        lock(&self.jobs).push(Box::new(job));
        self.nudge();
    }

    pub fn nudge(&self) {
        let _ = rustix::io::write(&self.wake, &1u64.to_ne_bytes());
    }
}
