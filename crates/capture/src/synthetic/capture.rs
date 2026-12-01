use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::{SyntheticCapturer, TARGET_NAME, fit, hdr::hdr_table};
use crate::{CaptureError, CaptureOptions, CaptureTarget, CapturedFrame, Capturer, FramePixels};

const RENDER_MARGIN: Duration = Duration::from_millis(1);

impl Capturer for SyntheticCapturer {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        Ok(vec![CaptureTarget::Monitor {
            id: 0,
            name: TARGET_NAME.to_owned(),
        }])
    }

    fn start(&mut self, _target: &CaptureTarget) -> Result<(), CaptureError> {
        self.next_tick = Some(Instant::now() + self.period);
        Ok(())
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        let Some(tick) = self.next_tick else {
            return Err(CaptureError::Backend("capture not started".into()));
        };
        let frame_id = self.next_id;
        let budget = self.render_cost.saturating_mul(2) + RENDER_MARGIN;
        if let Some(start) = tick.checked_sub(budget) {
            let now = Instant::now();
            if now < start {
                thread::sleep(start - now);
            }
        }
        let render_start = Instant::now();
        let (data, cursor) = self.render(frame_id);
        let pixels = match &self.hdr {
            Some(table) => FramePixels::Rgba16F {
                data: self.to_hdr(table, &data, frame_id),
                stride: self.width * 8,
            },
            None => FramePixels::Bgra {
                data,
                stride: self.width * 4,
            },
        };
        self.render_cost = render_start.elapsed();

        let now = Instant::now();
        let captured_at = if now < tick {
            thread::sleep(tick - now);
            self.next_tick = Some(tick + self.period);
            tick
        } else {
            let behind = now - tick;
            let missed = behind.as_nanos() / self.period.as_nanos().max(1);
            let skip = u32::try_from(missed + 1).unwrap_or(u32::MAX);
            self.next_tick = Some(tick + self.period.saturating_mul(skip));
            now
        };
        self.next_id += 1;
        Ok(CapturedFrame {
            frame_id,
            width: self.width,
            height: self.height,
            captured_at,
            cursor: Some(cursor),
            cursor_shape: Some(Arc::clone(&self.cursor_shape)),
            pixels,
            cpu_copies: 0,
        })
    }

    fn stop(&mut self) {
        self.next_tick = None;
    }

    fn set_options(&mut self, options: CaptureOptions) -> CaptureOptions {
        self.hdr = options.hdr.then(|| Box::new(hdr_table()));
        let period = Duration::from_secs(1) / options.max_fps.max(1);
        if period != self.period {
            self.period = period;
            if self.next_tick.is_some() {
                self.next_tick = Some(Instant::now() + period);
            }
        }
        self.set_size(match options.max_size {
            Some(max) => fit(self.native, max),
            None => self.native,
        });
        options
    }
}
