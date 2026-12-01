use coroom_capture::{CaptureOptions, GpuFrames};
use coroom_codec::{GpuInput, VideoFormat};

use super::capture_gpu_frames;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopbackConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub frames: Option<u64>,
    pub yuv444: bool,
    pub hdr: bool,
}

impl Default for LoopbackConfig {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: 60,
            bitrate_kbps: 10_000,
            frames: None,
            yuv444: false,
            hdr: false,
        }
    }
}

impl LoopbackConfig {
    pub fn format_candidates(&self) -> Vec<VideoFormat> {
        let mut out = Vec::with_capacity(3);
        if self.hdr {
            out.push(VideoFormat::HDR10_420);
        }
        if self.yuv444 {
            out.push(VideoFormat::SDR_444);
        }
        out.push(VideoFormat::SDR_420);
        out
    }

    pub fn wanted_format(&self) -> VideoFormat {
        self.format_candidates()
            .first()
            .copied()
            .unwrap_or(VideoFormat::SDR_420)
    }

    pub fn stream_size(&self, captured: (u32, u32)) -> (u32, u32) {
        coroom_transport::proto::video::fit(captured, (self.width, self.height))
    }

    pub fn capture_options(&self) -> CaptureOptions {
        CaptureOptions {
            max_fps: self.fps,
            hdr: self.hdr,
            max_size: Some((self.width, self.height)),
        }
    }

    pub fn gpu_frames(&self, input: &GpuInput) -> GpuFrames {
        if self.yuv444 || self.hdr {
            GpuFrames::Off
        } else {
            capture_gpu_frames(input)
        }
    }
}
