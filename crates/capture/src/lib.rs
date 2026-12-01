pub mod idle;
pub mod pool;
pub mod synthetic;

mod capturer;
mod counters;
mod cursor;
mod error;
mod frame;
mod portal;
mod share;

pub use capturer::Capturer;
pub use counters::{SourceCounters, source_counters};
pub use cursor::{CURSOR_MAX_SIDE, CursorShape, CursorState, CursorUpdate};
pub use error::{Backend, CaptureError};
#[cfg(windows)]
pub use frame::D3D11Frame;
pub use frame::{CaptureOptions, CapturedFrame, FramePixels, GpuFrames, Release};
#[cfg(unix)]
pub use frame::{DmaBufFrame, DmaBufPlane};
pub use portal::{EisSocket, RemoteDesktopShare, SharedArea};
pub use share::{
    CaptureTarget, PickedShare, RemoteControlDenied, RestoreTokenSink, ShareChoice, ShareKind,
};

#[cfg_attr(
    not(any(
        all(feature = "wgc", target_os = "windows"),
        all(feature = "pipewire", target_os = "linux")
    )),
    allow(dead_code)
)]
mod pacer;
#[cfg_attr(
    not(any(
        all(feature = "wgc", target_os = "windows"),
        all(feature = "pipewire", target_os = "linux")
    )),
    allow(unused_imports)
)]
pub(crate) use pacer::FramePacer;

#[cfg(any(
    all(feature = "pipewire", target_os = "linux"),
    all(feature = "wgc", target_os = "windows")
))]
mod mailbox;

#[cfg(all(feature = "pipewire", target_os = "linux"))]
pub mod pipewire;

#[cfg(all(feature = "wgc", target_os = "windows"))]
pub mod wgc;

#[cfg(all(feature = "pipewire", target_os = "linux"))]
#[path = "platform/pipewire.rs"]
mod platform;

#[cfg(all(feature = "wgc", target_os = "windows"))]
#[path = "platform/wgc.rs"]
mod platform;

#[cfg(not(any(
    all(feature = "pipewire", target_os = "linux"),
    all(feature = "wgc", target_os = "windows")
)))]
#[path = "platform/none.rs"]
mod platform;

pub fn pick_share(kind: ShareKind) -> Result<Option<PickedShare>, CaptureError> {
    platform::pick_share(kind)
}

pub fn share_targets(kind: ShareKind) -> Result<Vec<CaptureTarget>, CaptureError> {
    platform::share_targets(kind)
}

pub fn share_capturer(
    choice: &ShareChoice,
    on_token: Option<RestoreTokenSink>,
) -> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    platform::share_capturer(choice, on_token)
}

pub fn share_capturer_with_input(
    choice: &ShareChoice,
    input_token: Option<String>,
    on_token: Option<RestoreTokenSink>,
) -> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    platform::share_capturer_with_input(choice, input_token, on_token)
}

pub fn allow_remote_control() -> Result<Option<String>, RemoteControlDenied> {
    platform::allow_remote_control()
}

pub fn compiled_backends() -> Vec<Backend> {
    let mut backends = vec![Backend::Synthetic];
    backends.extend(platform::BACKEND);
    backends
}

pub fn screen_capturer() -> Result<Box<dyn Capturer>, CaptureError> {
    platform::screen_capturer()
}

pub fn screen_capturer_restoring(
    restore_token: Option<String>,
    on_token: Option<RestoreTokenSink>,
) -> Result<Box<dyn Capturer>, CaptureError> {
    platform::screen_capturer_restoring(restore_token, on_token)
}

pub fn screen_capturer_sharing_input()
-> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    platform::screen_capturer_sharing_input()
}

pub fn probe_screen_capture() -> Result<Option<String>, CaptureError> {
    platform::probe()
}
