use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::mediacodec::decoder::{CodecOps, OutputEvent, OutputFormat, QueueError};
use crate::mediacodec::info::{FormatParams, KEY_MAX_INPUT_SIZE};
use crate::mediacodec::surface::{OutputSurface, Release};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Prompt,
    HoldsOne,
}

#[derive(Debug, Default)]
pub(super) struct FakeState {
    pub(super) free_inputs: VecDeque<usize>,
    pub(super) outputs: VecDeque<OutputEvent>,
    pub(super) held: Option<(usize, u64)>,
    pub(super) next_output: usize,
    pub(super) queued: Vec<(usize, usize, u64)>,
    pub(super) released: Vec<(usize, Release)>,
    pub(super) surfaces: Vec<Option<OutputSurface>>,
    pub(super) waits: Vec<Duration>,
    pub(super) flushes: u32,
    pub(super) reconfigures: Vec<FormatParams>,
    pub(super) capacity: usize,
    pub(super) fail_dequeue: bool,
    pub(super) fail_flush: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Fake {
    mode: Mode,
    state: Arc<Mutex<FakeState>>,
}

impl Fake {
    pub(super) fn new(mode: Mode) -> Self {
        let state = FakeState {
            free_inputs: (0..4).collect(),
            capacity: 1024,
            ..FakeState::default()
        };
        Self {
            mode,
            state: Arc::new(Mutex::new(state)),
        }
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap()
    }

    pub(super) fn emit(state: &mut FakeState, pts_us: u64) {
        let index = state.next_output;
        state.next_output += 1;
        state.outputs.push_back(OutputEvent::Frame {
            index,
            pts_us,
            flags: 0,
        });
    }
}

impl CodecOps for Fake {
    fn dequeue_input(&self, _timeout: Duration) -> Result<Option<usize>, String> {
        Ok(self.lock().free_inputs.pop_front())
    }

    fn queue_input(&self, index: usize, data: &[&[u8]], pts_us: u64) -> Result<(), QueueError> {
        let mut state = self.lock();
        let len: usize = data.iter().map(|part| part.len()).sum();
        if len > state.capacity {
            state.free_inputs.push_front(index);
            return Err(QueueError::TooLarge {
                capacity: state.capacity,
            });
        }
        state.queued.push((index, len, pts_us));
        state.free_inputs.push_back(index);
        match self.mode {
            Mode::Prompt => Self::emit(&mut state, pts_us),
            Mode::HoldsOne => {
                if let Some((_, held)) = state.held.take() {
                    Self::emit(&mut state, held);
                }
                state.held = Some((index, pts_us));
            }
        }
        Ok(())
    }

    fn dequeue_output(&self, timeout: Duration) -> Result<OutputEvent, String> {
        let mut state = self.lock();
        if state.fail_dequeue {
            return Err("AMEDIA_ERROR_UNKNOWN".to_owned());
        }
        state.waits.push(timeout);
        Ok(state.outputs.pop_front().unwrap_or(OutputEvent::TryAgain))
    }

    fn output_format(&self) -> OutputFormat {
        OutputFormat {
            width: Some(1920),
            height: Some(1088),
            crop: Some((0, 0, 1919, 1079)),
        }
    }

    fn release_output(&self, index: usize, how: Release) -> Result<(), String> {
        self.lock().released.push((index, how));
        Ok(())
    }

    fn set_output(&self, surface: Option<&OutputSurface>) -> Result<(), String> {
        self.lock().surfaces.push(surface.cloned());
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        let mut state = self.lock();
        state.flushes += 1;
        state.outputs.clear();
        state.held = None;
        if state.fail_flush {
            return Err("error state".to_owned());
        }
        Ok(())
    }

    fn reconfigure(
        &mut self,
        params: &FormatParams,
        surface: Option<&OutputSurface>,
    ) -> Result<(), String> {
        let mut state = self.lock();
        state.reconfigures.push(params.clone());
        state.surfaces.push(surface.cloned());
        state.outputs.clear();
        state.held = None;
        state.fail_dequeue = false;
        state.fail_flush = false;
        if let Some(size) = params.i32(KEY_MAX_INPUT_SIZE) {
            state.capacity = usize::try_from(size).unwrap();
        }
        Ok(())
    }
}
