mod frame;
#[cfg(test)]
#[cfg(not(target_os = "android"))]
mod tests;

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

pub(crate) use frame::{OutputOwner, Release};
pub use frame::{PresentOutcome, SurfaceFrame};

#[derive(Clone, PartialEq, Eq)]
pub struct OutputSurface {
    #[cfg(target_os = "android")]
    window: ndk::native_window::NativeWindow,
    #[cfg(not(target_os = "android"))]
    id: u64,
}

impl OutputSurface {
    #[cfg(target_os = "android")]
    pub fn new(window: ndk::native_window::NativeWindow) -> Self {
        Self { window }
    }

    #[cfg(target_os = "android")]
    pub fn window(&self) -> &ndk::native_window::NativeWindow {
        &self.window
    }

    #[cfg(all(test, not(target_os = "android")))]
    pub(crate) fn fake(id: u64) -> Self {
        Self { id }
    }
}

impl fmt::Debug for OutputSurface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(target_os = "android")]
        {
            write!(f, "OutputSurface({:?})", self.window.ptr())
        }
        #[cfg(not(target_os = "android"))]
        {
            write!(f, "OutputSurface(#{})", self.id)
        }
    }
}

pub(crate) trait SurfaceUser: Send + Sync {
    fn surface_changed(&self, surface: Option<&OutputSurface>);
}

#[derive(Default)]
struct SlotState {
    surface: Option<OutputSurface>,
    users: Vec<Weak<dyn SurfaceUser>>,
}

#[derive(Default)]
struct SlotInner {
    state: Mutex<SlotState>,
    visible: AtomicBool,
}

#[derive(Clone, Default)]
pub struct SurfaceSlot {
    inner: Arc<SlotInner>,
}

impl SurfaceSlot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, surface: OutputSurface) {
        let mut state = self.lock();
        if state.surface.as_ref() != Some(&surface) {
            for user in live_users(&mut state.users) {
                user.surface_changed(Some(&surface));
            }
            state.surface = Some(surface);
        }
        self.inner.visible.store(true, Ordering::Release);
    }

    pub fn clear(&self) {
        let mut state = self.lock();
        self.inner.visible.store(false, Ordering::Release);
        if state.surface.take().is_some() {
            for user in live_users(&mut state.users) {
                user.surface_changed(None);
            }
        }
    }

    pub fn surface(&self) -> Option<OutputSurface> {
        self.lock().surface.clone()
    }

    pub fn is_visible(&self) -> bool {
        self.inner.visible.load(Ordering::Acquire)
    }

    pub fn same(&self, other: &SurfaceSlot) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    pub(crate) fn attach_with<T, E>(
        &self,
        f: impl FnOnce(Option<&OutputSurface>) -> Result<(T, Arc<dyn SurfaceUser>), E>,
    ) -> Result<T, E> {
        let mut state = self.lock();
        let (value, user) = f(state.surface.as_ref())?;
        state.users.push(Arc::downgrade(&user));
        Ok(value)
    }

    pub(crate) fn with_surface<T>(&self, f: impl FnOnce(Option<&OutputSurface>) -> T) -> T {
        let state = self.lock();
        f(state.surface.as_ref())
    }

    fn lock(&self) -> MutexGuard<'_, SlotState> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn live_users(users: &mut Vec<Weak<dyn SurfaceUser>>) -> Vec<Arc<dyn SurfaceUser>> {
    users.retain(|user| user.strong_count() > 0);
    users.iter().filter_map(Weak::upgrade).collect()
}

impl fmt::Debug for SurfaceSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SurfaceSlot")
            .field("visible", &self.is_visible())
            .finish_non_exhaustive()
    }
}
