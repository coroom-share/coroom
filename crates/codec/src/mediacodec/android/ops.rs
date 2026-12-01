use std::mem::MaybeUninit;
use std::time::Duration;

use super::NdkCodec;
use crate::mediacodec::decoder::{CodecOps, OutputEvent, OutputFormat, QueueError};
use crate::mediacodec::info::FormatParams;
use crate::mediacodec::surface::{OutputSurface, Release};

impl CodecOps for NdkCodec {
    fn dequeue_input(&self, timeout: Duration) -> Result<Option<usize>, String> {
        self.shared
            .wait_for(timeout, |events| events.inputs.pop_front())
    }

    fn queue_input(&self, index: usize, data: &[&[u8]], pts_us: u64) -> Result<(), QueueError> {
        let total: usize = data.iter().map(|part| part.len()).sum();
        let Some(buffer) = self.codec.input_buffer(index) else {
            return Err(QueueError::Failed(format!(
                "AMediaCodec_getInputBuffer({index}) returned no buffer"
            )));
        };
        if total > buffer.len() {
            let capacity = buffer.len();
            self.shared.lock().inputs.push_front(index);
            return Err(QueueError::TooLarge { capacity });
        }
        let mut written = 0;
        for part in data {
            for (slot, byte) in buffer[written..written + part.len()].iter_mut().zip(*part) {
                *slot = MaybeUninit::new(*byte);
            }
            written += part.len();
        }
        self.codec
            .queue_input_buffer_by_index(index, 0, total, pts_us, 0)
            .map_err(|err| QueueError::Failed(format!("queueInputBuffer: {err}")))
    }

    fn dequeue_output(&self, timeout: Duration) -> Result<OutputEvent, String> {
        Ok(self
            .shared
            .wait_for(timeout, |events| events.outputs.pop_front())?
            .unwrap_or(OutputEvent::TryAgain))
    }

    fn output_format(&self) -> OutputFormat {
        self.shared.lock().format
    }

    fn release_output(&self, index: usize, how: Release) -> Result<(), String> {
        match how {
            Release::Discard => self.codec.release_output_buffer_by_index(index, false),
            Release::Render => self.codec.release_output_buffer_by_index(index, true),
            Release::RenderAt(ns) => self.codec.release_output_buffer_at_time_by_index(index, ns),
        }
        .map_err(|err| format!("releaseOutputBuffer: {err}"))
    }

    fn set_output(&self, surface: Option<&OutputSurface>) -> Result<(), String> {
        let window = self.window_for(surface)?;
        self.codec
            .set_output_surface(&window)
            .map_err(|err| format!("setOutputSurface: {err}"))
    }

    fn flush(&mut self) -> Result<(), String> {
        self.codec.flush().map_err(|err| format!("flush: {err}"))?;
        self.shared.reset();
        self.codec.start().map_err(|err| format!("start: {err}"))
    }

    fn reconfigure(
        &mut self,
        params: &FormatParams,
        surface: Option<&OutputSurface>,
    ) -> Result<(), String> {
        let _ = self.codec.stop();
        self.configure(params, surface)?;
        self.codec.start().map_err(|err| format!("start: {err}"))
    }
}

impl Drop for NdkCodec {
    fn drop(&mut self) {
        let _ = self.codec.stop();
    }
}
