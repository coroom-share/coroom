use std::sync::{Mutex, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use super::{CLOSED, CodecOps, Factory};
use crate::mediacodec::info::FormatParams;
use crate::mediacodec::surface::{
    OutputOwner, OutputSurface, PresentOutcome, Release, SurfaceSlot, SurfaceUser,
};

pub(super) struct CellState<C> {
    pub(super) codec: Option<C>,
    pub(super) generation: u64,
}

pub(crate) struct CodecCell<C> {
    state: RwLock<CellState<C>>,
    slot: SurfaceSlot,
    surface_error: Mutex<Option<String>>,
}

impl<C: CodecOps> CodecCell<C> {
    pub(super) fn new(slot: SurfaceSlot) -> Self {
        Self {
            state: RwLock::new(CellState {
                codec: None,
                generation: 0,
            }),
            slot,
            surface_error: Mutex::new(None),
        }
    }

    pub(super) fn read(&self) -> RwLockReadGuard<'_, CellState<C>> {
        self.state.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn write(&self) -> RwLockWriteGuard<'_, CellState<C>> {
        self.state.write().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn take_surface_error(&self) -> Option<String> {
        self.surface_error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    pub(super) fn flush(&self) -> Result<(), String> {
        let mut state = self.write();
        state.generation += 1;
        match state.codec.as_mut() {
            Some(codec) => codec.flush(),
            None => Err(CLOSED.to_owned()),
        }
    }

    pub(super) fn reconfigure(&self, params: &FormatParams) -> Result<(), String> {
        self.slot.with_surface(|surface| {
            let mut state = self.write();
            state.generation += 1;
            match state.codec.as_mut() {
                Some(codec) => codec.reconfigure(params, surface),
                None => Err(CLOSED.to_owned()),
            }
        })
    }

    pub(super) fn recreate(
        &self,
        factory: &Factory<C>,
        params: &FormatParams,
    ) -> Result<(), String> {
        self.slot.with_surface(|surface| {
            let mut state = self.write();
            state.generation += 1;
            drop(state.codec.take());
            state.codec = Some(factory(params, surface)?);
            Ok(())
        })
    }

    pub(super) fn close(&self) {
        let mut state = self.write();
        state.generation += 1;
        drop(state.codec.take());
    }
}

impl<C: CodecOps> OutputOwner for CodecCell<C> {
    fn release(&self, index: usize, generation: u64, how: Release) -> PresentOutcome {
        let state = self.read();
        let Some(codec) = state.codec.as_ref() else {
            return PresentOutcome::Stale;
        };
        if state.generation != generation {
            return PresentOutcome::Stale;
        }
        let hidden = how != Release::Discard && !self.slot.is_visible();
        let how = if hidden { Release::Discard } else { how };
        match codec.release_output(index, how) {
            Ok(()) if hidden => PresentOutcome::Hidden,
            Ok(()) if how == Release::Discard => PresentOutcome::Discarded,
            Ok(()) => PresentOutcome::Shown,
            Err(err) => PresentOutcome::Failed(err),
        }
    }
}

impl<C: CodecOps> SurfaceUser for CodecCell<C> {
    fn surface_changed(&self, surface: Option<&OutputSurface>) {
        let state = self.read();
        if let Some(codec) = state.codec.as_ref()
            && let Err(err) = codec.set_output(surface)
        {
            *self
                .surface_error
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(err);
        }
    }
}
