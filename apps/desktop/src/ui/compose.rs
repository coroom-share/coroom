use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use coroom_render::RenderError;
use coroom_render::hdr::{HDR_FORMAT, HdrOutput};
use coroom_render::layer::VideoLayer;
use coroom_render::overlay::OverlayBlit;
use coroom_render::wgpu::{
    Acquired, GpuContext, HdrSurface, SurfaceSetup, acquire, configure_surface,
};
use iced_core::Color;
use iced_wgpu::wgpu;

use super::video::VideoFeed;

mod composite;

mod draw;

pub(crate) struct UiTexture {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    size: (u32, u32),
    drawn: bool,
}

pub(crate) struct Inner {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    render_format: wgpu::TextureFormat,
    hdr: Option<(HdrOutput, HdrSurface)>,
    blit: OverlayBlit,
    ui: Option<UiTexture>,
    ui_back: Option<UiTexture>,
    background: wgpu::Color,
    feeds: Vec<Weak<VideoFeed>>,
    layers: HashMap<u64, VideoLayer>,
    outdated: bool,
    rejected: bool,
    presented: u64,
    low_latency_mode: wgpu::PresentMode,
    vsync: bool,
    ui_pending: bool,
    last_video: Option<Instant>,
    video_interval: Option<Duration>,
}

impl Inner {
    fn reject(&mut self, err: &RenderError) {
        tracing::error!(error = %err, "the GPU can no longer show the window");
        self.rejected = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Present {
    Now,
    WithVideo,
}

pub struct Compositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    inner: Mutex<Inner>,
    submit: Mutex<()>,
    ui_frame_wanted: AtomicBool,
}

impl std::fmt::Debug for Compositor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compositor").finish_non_exhaustive()
    }
}

fn clear_color(color: Color) -> wgpu::Color {
    let [r, g, b, a] = iced_wgpu::graphics::color::pack(color).components();
    wgpu::Color {
        r: f64::from(r),
        g: f64::from(g),
        b: f64::from(b),
        a: f64::from(a),
    }
}

impl Compositor {
    pub fn new(
        gpu: &GpuContext,
        surface: wgpu::Surface<'static>,
        setup: &SurfaceSetup,
        hdr: Option<(HdrOutput, HdrSurface)>,
    ) -> Arc<Self> {
        let blit = OverlayBlit::new(&gpu.device, setup.render_format);
        Arc::new(Self {
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            inner: Mutex::new(Inner {
                surface,
                config: setup.config.clone(),
                render_format: setup.render_format,
                hdr,
                blit,
                ui: None,
                ui_back: None,
                background: wgpu::Color::TRANSPARENT,
                feeds: Vec::new(),
                layers: HashMap::new(),
                outdated: false,
                rejected: false,
                presented: 0,
                low_latency_mode: setup.config.present_mode,
                vsync: false,
                ui_pending: false,
                last_video: None,
                video_interval: None,
            }),
            submit: Mutex::new(()),
            ui_frame_wanted: AtomicBool::new(false),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn configure(&self, inner: &mut Inner) {
        if inner.rejected {
            return;
        }
        if let Err(err) = configure_surface(&inner.surface, &self.device, &inner.config) {
            inner.reject(&err);
        }
    }

    pub fn rejected(&self) -> bool {
        self.lock().rejected
    }

    fn submit_lock(&self) -> MutexGuard<'_, ()> {
        self.submit.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn render_format(&self) -> wgpu::TextureFormat {
        self.lock().render_format
    }

    pub fn is_hdr(&self) -> bool {
        self.lock().hdr.is_some()
    }

    pub fn presented(&self) -> u64 {
        self.lock().presented
    }

    pub fn resize(&self, width: u32, height: u32) {
        let mut inner = self.lock();
        inner.config.width = width.max(1);
        inner.config.height = height.max(1);
        self.configure(&mut inner);
        inner.outdated = false;
        inner.ui = None;
        inner.ui_back = None;
    }

    pub fn register(&self, feed: &Arc<VideoFeed>) {
        let mut inner = self.lock();
        inner.feeds.retain(|weak| weak.strong_count() > 0);
        inner.feeds.push(Arc::downgrade(feed));
    }
}
