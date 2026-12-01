use super::*;

#[derive(Default)]
pub struct CursorSlot {
    state: Mutex<Option<CursorState>>,
    seq: AtomicU64,
    shapes: Mutex<Vec<Arc<CursorShape>>>,
}

impl CursorSlot {
    pub(super) fn update(&self, cursor: CursorState, shape: Option<Arc<CursorShape>>) {
        if let Some(shape) = shape {
            let mut shapes = lock(&self.shapes);
            if !shapes.iter().any(|known| known.shape_id == shape.shape_id) {
                if shapes.len() >= CURSOR_SHAPES {
                    shapes.remove(0);
                }
                shapes.push(shape);
            }
        }
        let mut state = lock(&self.state);
        if state.as_ref() != Some(&cursor) {
            *state = Some(cursor);
            self.seq.fetch_add(1, Ordering::AcqRel);
        }
    }

    pub fn current(&self) -> (u64, Option<CursorState>) {
        (self.seq.load(Ordering::Acquire), *lock(&self.state))
    }

    pub fn shape(&self, shape_id: u64) -> Option<Arc<CursorShape>> {
        lock(&self.shapes)
            .iter()
            .find(|shape| shape.shape_id == shape_id)
            .cloned()
    }
}

impl CursorSink for CursorSlot {
    fn cursor_moved(&self, cursor: CursorState, shape: Option<Arc<CursorShape>>) {
        self.update(cursor, shape);
    }
}

pub(super) struct SurfaceSink {
    pub(super) cursor: Arc<CursorSlot>,
    pub(super) shown: bool,
}

impl FrameSink for SurfaceSink {
    fn present(&mut self, frame: DecodedFrame) -> Result<(), SinkError> {
        if let Some(cursor) = frame.cursor {
            self.cursor.update(cursor, frame.cursor_shape.clone());
        }
        self.shown = match &frame.frame.gpu {
            Some(GpuImage::MediaCodec(image)) => image.present().shown(),
            _ => false,
        };
        Ok(())
    }

    fn shown(&self) -> bool {
        self.shown
    }

    fn cursor_sink(&self) -> Option<Arc<dyn CursorSink>> {
        Some(Arc::clone(&self.cursor) as Arc<dyn CursorSink>)
    }
}

pub(super) struct EventMotors(pub(super) Emit);

impl AndroidMotors for EventMotors {
    fn set(&mut self, device_id: i32, slot: u8, rumble: Rumble) -> Result<(), String> {
        (self.0)(UiEvent::Rumble {
            device_id,
            slot,
            strong: rumble.strong,
            weak: rumble.weak,
        });
        Ok(())
    }
}
