#![allow(unsafe_code)]

mod allow;
mod buffer;
mod capturer;
mod capturing;
mod cursor;
mod diag;
mod format;
mod input;
mod negotiate;
mod params;
mod pixels;
mod portal;
mod process;
mod restore;
mod running;
mod screencast;
mod session;
mod state;
mod stream;
#[cfg(test)]
mod tests;

use std::time::Duration;

use crate::CaptureError;

pub use allow::allow_remote_control;
pub use capturer::PipeWireCapturer;
pub use portal::{TARGET_NAME, portal_status};
pub use screencast::pick;

const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

const PORTAL_TIMEOUT: Duration = Duration::from_secs(10);

const DIALOG_TIMEOUT: Duration = Duration::from_secs(180);

const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(5);

const MAX_PTS_AGE: Duration = Duration::from_secs(1);

const CURSOR_BITMAP_SIDE: usize = 64;

fn backend(what: impl std::fmt::Display) -> CaptureError {
    CaptureError::Backend(what.to_string())
}
