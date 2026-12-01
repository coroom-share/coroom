use super::*;

#[derive(Default)]
pub(crate) struct CursorCache(Mutex<Option<(Arc<CursorShape>, Arc<CursorImage>)>>);

impl CursorCache {
    pub(crate) fn image(&self, shape: Option<&Arc<CursorShape>>) -> Option<Arc<CursorImage>> {
        let shape = shape?;
        let mut cache = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((last, image)) = cache.as_ref()
            && (Arc::ptr_eq(shape, last) || last.shape_id == shape.shape_id)
        {
            return Some(Arc::clone(image));
        }
        let image = Arc::new(to_cursor_image(shape));
        *cache = Some((Arc::clone(shape), Arc::clone(&image)));
        Some(image)
    }
}

pub(crate) fn overlay(cursor: CursorState) -> CursorOverlay {
    CursorOverlay {
        x: cursor.x,
        y: cursor.y,
        visible: cursor.visible,
    }
}

pub struct CursorPump {
    pub(crate) feed: Weak<VideoFeed>,
    pub(crate) cache: Arc<CursorCache>,
    pub(crate) pending: Mutex<Option<(CursorState, Option<Arc<CursorShape>>)>>,
    pub(crate) changed: Condvar,
    pub(crate) stop: AtomicBool,
}

impl CursorPump {
    pub(crate) fn spawn(feed: &Arc<VideoFeed>, cache: Arc<CursorCache>) -> Option<Arc<Self>> {
        let pump = Arc::new(Self {
            feed: Arc::downgrade(feed),
            cache,
            pending: Mutex::new(None),
            changed: Condvar::new(),
            stop: AtomicBool::new(false),
        });
        let worker = Arc::clone(&pump);
        std::thread::Builder::new()
            .name("cursor".into())
            .spawn(move || worker.run())
            .map_err(|err| tracing::warn!(error = %err, "no thread for the cursor"))
            .ok()?;
        Some(pump)
    }

    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        self.changed.notify_all();
    }

    fn next(&self) -> Option<(CursorState, Option<Arc<CursorShape>>)> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if let Some(item) = pending.take() {
                return Some(item);
            }
            pending = self
                .changed
                .wait(pending)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn run(&self) {
        let mut last = Instant::now() - CURSOR_PERIOD;
        while let Some((mut cursor, mut shape)) = self.next() {
            let since = last.elapsed();
            if since < CURSOR_PERIOD {
                std::thread::sleep(CURSOR_PERIOD - since);
                if let Some(newer) = self
                    .pending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take()
                {
                    (cursor, shape) = newer;
                }
            }
            let Some(feed) = self.feed.upgrade() else {
                return;
            };
            let image = self.cache.image(shape.as_ref());
            if feed.set_cursor(Some(overlay(cursor)), image) {
                feed.present_now();
            }
            last = Instant::now();
        }
    }
}

impl CursorSink for CursorPump {
    fn cursor_moved(&self, cursor: CursorState, shape: Option<Arc<CursorShape>>) {
        *self.pending.lock().unwrap_or_else(PoisonError::into_inner) = Some((cursor, shape));
        self.changed.notify_one();
    }
}
