use super::*;

impl Compositor {
    pub fn configure_hdr(
        &self,
        gpu: &GpuContext,
        width: u32,
        height: u32,
        wanted: bool,
    ) -> Result<SurfaceSetup, coroom_render::RenderError> {
        let mut inner = self.lock();
        let setup = gpu.surface_setup_with(&inner.surface, width, height, wanted)?;
        inner.low_latency_mode = setup.config.present_mode;
        inner.config = setup.config.clone();
        if inner.vsync {
            inner.config.present_mode = wgpu::PresentMode::Fifo;
        }
        self.configure(&mut inner);
        if setup.render_format != inner.render_format {
            inner.render_format = setup.render_format;
            inner.blit = OverlayBlit::new(&self.device, setup.render_format);
            inner.layers.clear();
        }
        inner.ui = None;
        inner.ui_back = None;
        inner.hdr = crate::ui::runner::make_hdr(gpu, setup.hdr);
        inner.outdated = false;
        Ok(setup)
    }

    pub fn set_vsync(&self, on: bool) {
        let mut inner = self.lock();
        if inner.vsync == on {
            return;
        }
        inner.vsync = on;
        inner.config.present_mode = if on {
            wgpu::PresentMode::Fifo
        } else {
            inner.low_latency_mode
        };
        inner.outdated = true;
    }

    pub fn draw_ui(
        &self,
        background: Color,
        present: Present,
        draw: impl FnOnce(&wgpu::TextureView),
        before_present: impl FnOnce(),
    ) {
        let (view, size) = {
            let mut inner = self.lock();
            let size = (inner.config.width, inner.config.height);
            if inner.ui_back.as_ref().is_none_or(|ui| ui.size != size) {
                let ui = self.make_ui_texture(&inner, size);
                inner.ui_back = Some(ui);
            }
            let view = inner
                .ui_back
                .as_ref()
                .map(|ui| ui.view.clone())
                .expect("ui_back texture was just created");
            (view, size)
        };
        {
            let _order = self.submit_lock();
            draw(&view);
        }
        let mut inner = self.lock();
        inner.background = clear_color(background);
        if inner.ui_back.as_ref().is_some_and(|ui| ui.size == size) {
            let inner = &mut *inner;
            std::mem::swap(&mut inner.ui, &mut inner.ui_back);
            if let Some(ui) = inner.ui.as_mut() {
                ui.drawn = true;
            }
        }
        match present {
            Present::Now => self.composite(&mut inner, Some(before_present)),
            Present::WithVideo => inner.ui_pending = true,
        }
    }

    pub fn present_video(&self, frame: bool) -> bool {
        let mut inner = self.lock();
        if frame {
            let now = Instant::now();
            if let Some(last) = inner.last_video {
                let gap = now.saturating_duration_since(last);
                inner.video_interval = Some(match inner.video_interval {
                    Some(mean) if gap > mean * 2 => mean,
                    Some(mean) => (mean * 7 + gap) / 8,
                    None => gap,
                });
            }
            inner.last_video = Some(now);
        }
        self.composite(&mut inner, None::<fn()>);
        self.ui_frame_wanted.swap(false, Ordering::AcqRel)
    }

    pub fn video_interval(&self, now: Instant) -> Option<Duration> {
        let inner = self.lock();
        let interval = inner.video_interval?;
        let last = inner.last_video?;
        (now.saturating_duration_since(last) <= interval * 2).then_some(interval)
    }

    pub fn want_ui_frame(&self) {
        self.ui_frame_wanted.store(true, Ordering::Release);
    }

    pub fn ui_pending(&self) -> bool {
        self.lock().ui_pending
    }
}
