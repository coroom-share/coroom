use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Instant;

use wayland_client::Connection;
use wayland_client::backend::Backend;
use winit::event_loop::OwnedDisplayHandle;
use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};

use super::Offered;
use super::window::Listener;

mod device;
mod drag;
mod events;
mod fetch;
mod kinds;
mod offer;
mod pipe;
mod portal;
mod seat;
mod source;
#[cfg(test)]
mod tests;
mod worker;

pub use device::Device;
pub(super) use portal::{pick, save};

static CURRENT: Mutex<Weak<device::Shared>> = Mutex::new(Weak::new());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn connect(display: OwnedDisplayHandle, drops: Listener) -> Option<Device> {
    let RawDisplayHandle::Wayland(handle) = display.display_handle().ok()?.as_raw() else {
        return None;
    };
    let connection = foreign(handle.display.as_ptr());
    match Device::start(connection, Some(display), drops) {
        Ok(device) => {
            *lock(&CURRENT) = Arc::downgrade(&device.shared);
            Some(device)
        }
        Err(err) => {
            tracing::warn!(error = %err, "no clipboard on this display");
            None
        }
    }
}

#[allow(unsafe_code)]
fn foreign(display: *mut c_void) -> Connection {
    Connection::from_backend(unsafe { Backend::from_foreign_display(display.cast()) })
}

pub(super) async fn paste() -> Vec<Offered> {
    let Some(shared) = lock(&CURRENT).upgrade() else {
        return Vec::new();
    };
    elsewhere(move || shared.pictures())
        .await
        .unwrap_or_default()
}

fn aside(job: impl FnOnce() + Send + 'static) {
    if let Err(err) = std::thread::Builder::new()
        .name("coroom-clip-io".into())
        .spawn(job)
    {
        tracing::warn!(error = %err, "no thread for a clipboard transfer");
    }
}

fn within<T: Send + 'static>(
    until: Instant,
    job: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (done, result) = std::sync::mpsc::channel();
    aside(move || {
        let _ = done.send(job());
    });
    let left = until.saturating_duration_since(Instant::now());
    result.recv_timeout(left).ok()
}

async fn elsewhere<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, result) = tokio::sync::oneshot::channel();
    aside(move || {
        let _ = done.send(job());
    });
    result.await.ok()
}
