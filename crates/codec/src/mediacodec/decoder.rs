mod cell;
mod decode;
mod machine;
mod pts;
#[cfg(test)]
#[cfg(not(target_os = "android"))]
mod tests;
mod wait;

use std::time::Duration;

use super::info::FormatParams;
use super::surface::{OutputSurface, Release};

#[cfg(any(test, target_os = "android"))]
pub(crate) use machine::MediaCodecDecoder;

pub const OUTPUT_WAIT_LIMIT: Duration = Duration::from_millis(250);

pub const PIPELINE_EVIDENCE: u32 = 3;

const GAP_WINDOW: usize = 16;

const KEYFRAME_WINDOW: usize = 8;

const PENDING_LIMIT: usize = 64;

pub(crate) const BUFFER_FLAG_END_OF_STREAM: u32 = 4;
pub(crate) const BUFFER_FLAG_DECODE_ONLY: u32 = 32;

const CLOSED: &str = "the decoder is closed";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputEvent {
    Frame {
        index: usize,
        pts_us: u64,
        flags: u32,
    },
    FormatChanged,
    TryAgain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum QueueError {
    TooLarge { capacity: usize },
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct OutputFormat {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub crop: Option<(i32, i32, i32, i32)>,
}

impl OutputFormat {
    pub fn visible_size(&self) -> Option<(u32, u32)> {
        if let Some((left, top, right, bottom)) = self.crop {
            let width = u32::try_from(i64::from(right) - i64::from(left) + 1).ok()?;
            let height = u32::try_from(i64::from(bottom) - i64::from(top) + 1).ok()?;
            if width > 0 && height > 0 {
                return Some((width, height));
            }
        }
        let width = u32::try_from(self.width?).ok()?;
        let height = u32::try_from(self.height?).ok()?;
        (width > 0 && height > 0).then_some((width, height))
    }
}

pub(crate) trait CodecOps: Send + Sync + 'static {
    fn dequeue_input(&self, timeout: Duration) -> Result<Option<usize>, String>;
    fn queue_input(&self, index: usize, data: &[&[u8]], pts_us: u64) -> Result<(), QueueError>;
    fn dequeue_output(&self, timeout: Duration) -> Result<OutputEvent, String>;
    fn output_format(&self) -> OutputFormat;
    fn release_output(&self, index: usize, how: Release) -> Result<(), String>;
    fn set_output(&self, surface: Option<&OutputSurface>) -> Result<(), String>;
    fn flush(&mut self) -> Result<(), String>;
    fn reconfigure(
        &mut self,
        params: &FormatParams,
        surface: Option<&OutputSurface>,
    ) -> Result<(), String>;
}

pub(crate) type Factory<C> =
    Box<dyn Fn(&FormatParams, Option<&OutputSurface>) -> Result<C, String> + Send>;
