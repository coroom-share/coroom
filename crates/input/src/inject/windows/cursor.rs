use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerArea {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

pub type PointerAreaSource = fn() -> Option<PointerArea>;

static AREA_SOURCE: RwLock<Option<PointerAreaSource>> = RwLock::new(None);

pub fn set_pointer_area_source(source: PointerAreaSource) {
    *AREA_SOURCE.write().unwrap_or_else(PoisonError::into_inner) = Some(source);
}

fn captured_area() -> Option<PointerArea> {
    let source = (*AREA_SOURCE.read().unwrap_or_else(PoisonError::into_inner))?;
    source().filter(|area| area.width > 0 && area.height > 0)
}

fn per_monitor_aware() {
    thread_local! {
        static AWARE: Cell<bool> = const { Cell::new(false) };
    }
    AWARE.with(|aware| {
        if !aware.get() {
            let _ =
                unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            aware.set(true);
        }
    });
}

pub(super) fn virtual_desktop() -> (i32, i32, i32, i32) {
    per_monitor_aware();
    let metric = |index| unsafe { GetSystemMetrics(index) };
    (
        metric(SM_XVIRTUALSCREEN),
        metric(SM_YVIRTUALSCREEN),
        metric(SM_CXVIRTUALSCREEN).max(1),
        metric(SM_CYVIRTUALSCREEN).max(1),
    )
}

pub(super) fn target_pixel(x: u16, y: u16) -> (i32, i32) {
    per_monitor_aware();
    let metric = |index| unsafe { GetSystemMetrics(index) };
    let area = captured_area().unwrap_or_else(|| PointerArea {
        left: 0,
        top: 0,
        width: metric(SM_CXSCREEN).max(1),
        height: metric(SM_CYSCREEN).max(1),
    });
    let to_pixel = |value: u16, start: i32, size: i32| {
        (f64::from(start) + f64::from(value) / 65535.0 * f64::from(size - 1)).round() as i32
    };
    (
        to_pixel(x, area.left, area.width),
        to_pixel(y, area.top, area.height),
    )
}

pub(super) fn place_cursor(x: u16, y: u16) {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    let (tx, ty) = target_pixel(x, y);
    let mut landed = POINT::default();
    if unsafe { GetCursorPos(&mut landed) }.is_ok()
        && ((landed.x - tx).abs() > 1 || (landed.y - ty).abs() > 1)
        && !REPORTED.swap(true, Ordering::Relaxed)
    {
        tracing::info!(
            target = ?(tx, ty),
            landed = ?(landed.x, landed.y),
            desktop = ?virtual_desktop(),
            area = ?captured_area(),
            "absolute mouse: SendInput left the cursor on another pixel; SetCursorPos corrects it"
        );
    }
    if let Err(err) = unsafe { SetCursorPos(tx, ty) } {
        tracing::debug!(error = %err, "SetCursorPos");
    }
}
