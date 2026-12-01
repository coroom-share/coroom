use super::*;

impl VideoFeed {
    pub fn new(
        importer: Option<VideoImporter>,
        wake: Wake,
        compositor: Option<&Arc<Compositor>>,
    ) -> Arc<Self> {
        let feed = Arc::new(Self {
            id: NEXT_FEED.fetch_add(1, Ordering::Relaxed),
            state: Mutex::default(),
            shown: Condvar::new(),
            wake,
            importer,
            compositor: compositor.map(Arc::downgrade),
        });
        if let Some(compositor) = compositor {
            compositor.register(&feed);
        }
        feed
    }

    pub fn detached() -> Arc<Self> {
        Self::new(None, Arc::new(|| {}), None)
    }

    pub fn is_composited(&self) -> bool {
        self.compositor.is_some()
    }

    pub(crate) fn area(&self) -> Option<[f32; 4]> {
        self.lock().area
    }

    pub(crate) fn set_area(&self, area: [f32; 4]) {
        self.lock().area = Some(area);
    }

    pub(crate) fn set_cursor(
        &self,
        cursor: Option<CursorOverlay>,
        cursor_image: Option<Arc<CursorImage>>,
    ) -> bool {
        let mut state = self.lock();
        if state.frame.is_none() {
            return false;
        }
        let same_image = match (&state.cursor_image, &cursor_image) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a.id == b.id,
            (None, None) => true,
            _ => false,
        };
        if state.cursor == cursor && same_image {
            return false;
        }
        state.cursor = cursor;
        state.cursor_image = cursor_image;
        true
    }

    pub(crate) fn present_now(&self) {
        if let Some(compositor) = self.compositor()
            && compositor.present_video(false)
        {
            (self.wake)();
        }
    }

    fn compositor(&self) -> Option<Arc<Compositor>> {
        self.compositor.as_ref().and_then(Weak::upgrade)
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, FeedState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn push(
        &self,
        frame: PresentFrame,
        cursor: Option<CursorOverlay>,
        cursor_image: Option<Arc<CursorImage>>,
    ) {
        let layout_changed = {
            let mut state = self.lock();
            let changed = state
                .frame
                .as_ref()
                .is_none_or(|last| (last.width, last.height) != (frame.width, frame.height));
            state.frame = Some(frame);
            state.cursor = cursor;
            state.cursor_image = cursor_image;
            changed
        };
        match self.compositor() {
            Some(compositor) => {
                if compositor.present_video(true) || layout_changed {
                    (self.wake)();
                }
            }
            None => (self.wake)(),
        }
    }

    pub fn push_and_wait(
        &self,
        frame: PresentFrame,
        cursor: Option<CursorOverlay>,
        cursor_image: Option<Arc<CursorImage>>,
        timeout: Duration,
    ) -> bool {
        let frame_id = frame.frame_id;
        self.push(frame, cursor, cursor_image);
        if self.compositor.is_some() {
            let state = self.lock();
            return !state.closed && state.shown.is_some_and(|shown| shown >= frame_id);
        }
        let deadline = Instant::now() + timeout;
        let mut state = self.lock();
        loop {
            if state.closed {
                return false;
            }
            if state.shown.is_some_and(|shown| shown >= frame_id) {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = self
                .shown
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub fn commit_shown(&self) {
        let mut state = self.lock();
        if state.uploaded.is_some() && state.uploaded != state.shown {
            state.shown = state.uploaded;
            self.shown.notify_all();
        }
    }

    pub fn close(&self) {
        self.lock().closed = true;
        self.shown.notify_all();
    }

    pub fn has_frame(&self) -> bool {
        self.lock().frame.is_some()
    }

    pub fn frame_size(&self) -> Option<(u32, u32)> {
        self.lock()
            .frame
            .as_ref()
            .map(|frame| (frame.width, frame.height))
    }

    pub fn cpu_copies(&self) -> u32 {
        self.lock().copies
    }

    pub(crate) fn prepare(
        &self,
        layer: &mut VideoLayer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        let mut state = self.lock();
        layer.set_cursor(device, queue, state.cursor, state.cursor_image.clone());
        let Some(frame) = state.frame.as_ref() else {
            return;
        };
        if layer.last_frame() == Some(frame.frame_id) {
            return;
        }
        let frame_id = frame.frame_id;
        match layer.upload(device, queue, self.importer.as_ref(), frame) {
            Ok(()) => {
                state.uploaded = Some(frame_id);
                state.copies = layer.cpu_copies();
            }
            Err(err) => {
                tracing::warn!(error = %err, "could not show the frame");
                state.uploaded = Some(frame_id);
            }
        }
    }
}
