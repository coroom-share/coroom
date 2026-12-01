mod guest;
mod host;
mod link;
mod mode;
mod packet;
mod pad;
mod pads;
mod pause;
mod permissions;
mod publish;
mod readers;
mod state;
#[cfg(test)]
mod tests;
mod worker;

use std::time::Duration;

use coroom_capture::{RemoteDesktopShare, SharedArea};
use coroom_input::inject::{EisConnection, EisProvider, PointerArea};

pub use guest::{GuestInput, PadReport};
pub(crate) use host::{HostInput, Job};
pub(crate) use link::open_guest_input;

pub const KEY_WAIT: Duration = Duration::from_secs(5);

const LATENCY_WINDOW: usize = 2048;
const MAX_NEGATIVE_US: i64 = 2_000;
const PUBLISH_PERIOD: Duration = Duration::from_millis(100);
const OUTPUTS_PERIOD: Duration = Duration::from_millis(5);

pub fn eis_provider(share: RemoteDesktopShare) -> EisProvider {
    Box::new(move || {
        share
            .wait(Duration::from_secs(300))
            .map(|socket| EisConnection {
                #[cfg(unix)]
                fd: socket.fd,
                area: pointer_area(socket.area),
            })
    })
}

fn pointer_area(area: SharedArea) -> PointerArea {
    match area {
        SharedArea::Unknown => PointerArea::Unknown,
        SharedArea::Monitor { x, y, mapping_id } => PointerArea::Monitor { x, y, mapping_id },
        SharedArea::Window { width, height } => PointerArea::Window { width, height },
    }
}

fn normalized(value: i32, side: u32) -> u16 {
    let side = f64::from(side.max(1));
    (f64::from(value).clamp(0.0, side) / side * f64::from(u16::MAX)).round() as u16
}
