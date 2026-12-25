use std::io::Write;
use std::sync::Arc;

use wayland_client::protocol::wl_data_source::{Event, WlDataSource};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::device::State;
use super::lock;

impl Dispatch<WlDataSource, ()> for State {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::Send { fd, .. } => {
                let text = Arc::clone(&lock(&state.shared.text));
                super::aside(move || {
                    let _ = rustix::io::ioctl_fionbio(&fd, false);
                    if let Err(err) = std::fs::File::from(fd).write_all(text.as_bytes()) {
                        tracing::debug!(error = %err, "the copied text was not read whole");
                    }
                });
            }
            Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}
