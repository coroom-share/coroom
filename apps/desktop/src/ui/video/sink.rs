use super::*;

pub struct FeedSink {
    pub(crate) feed: Arc<VideoFeed>,
    pub(crate) cache: Arc<CursorCache>,
    pub(crate) pump: Option<Arc<CursorPump>>,
    pub(crate) gpu: bool,
    pub(crate) shown: bool,
}

impl FeedSink {
    pub fn new(feed: Arc<VideoFeed>) -> Self {
        let cache = Arc::new(CursorCache::default());
        let pump = feed
            .is_composited()
            .then(|| CursorPump::spawn(&feed, Arc::clone(&cache)))
            .flatten();
        Self {
            feed,
            cache,
            pump,
            gpu: false,
            shown: true,
        }
    }
}

impl Drop for FeedSink {
    fn drop(&mut self) {
        if let Some(pump) = &self.pump {
            pump.stop();
        }
    }
}

impl FrameSink for FeedSink {
    fn present(&mut self, decoded: DecodedFrame) -> Result<(), SinkError> {
        let cursor = decoded.cursor.map(overlay);
        let image = self.cache.image(decoded.cursor_shape.as_ref());
        let frame = to_present_frame(decoded.frame)?;
        self.gpu = matches!(frame.image, PresentImage::Vulkan(_));
        self.shown = self.feed.push_and_wait(frame, cursor, image, SHOW_TIMEOUT);
        Ok(())
    }

    fn cpu_copies(&self) -> u32 {
        u32::from(!self.gpu)
    }

    fn shown(&self) -> bool {
        self.shown
    }

    fn cursor_sink(&self) -> Option<Arc<dyn CursorSink>> {
        self.pump
            .as_ref()
            .map(|pump| Arc::clone(pump) as Arc<dyn CursorSink>)
    }
}

pub fn video_view<'a, M: 'a>(feed: &Arc<VideoFeed>) -> Element<'a, M> {
    shader::Shader::new(VideoProgram {
        feed: Arc::clone(feed),
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

pub(crate) struct VideoProgram {
    pub(crate) feed: Arc<VideoFeed>,
}

impl<M> shader::Program<M> for VideoProgram {
    type State = ();
    type Primitive = VideoPrimitive;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> VideoPrimitive {
        VideoPrimitive {
            feed: Arc::clone(&self.feed),
        }
    }
}

#[derive(Debug)]
pub struct VideoPrimitive {
    pub(crate) feed: Arc<VideoFeed>,
}

pub struct VideoPipelines {
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) layers: HashMap<u64, VideoLayer>,
}

impl Pipeline for VideoPipelines {
    fn new(_device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            layers: HashMap::new(),
        }
    }
}

impl Primitive for VideoPrimitive {
    type Pipeline = VideoPipelines;

    fn prepare(
        &self,
        pipeline: &mut VideoPipelines,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        let area = [
            bounds.x * scale,
            bounds.y * scale,
            bounds.width * scale,
            bounds.height * scale,
        ];
        if self.feed.is_composited() {
            self.feed.set_area(area);
            return;
        }
        let format = pipeline.format;
        let layer = pipeline
            .layers
            .entry(self.feed.id)
            .or_insert_with(|| VideoLayer::new(device, queue, format));
        if format == coroom_render::hdr::HDR_FORMAT {
            layer.set_output(coroom_render::OutputMode::Hdr {
                headroom: hdr_headroom(),
            });
        }
        self.feed.prepare(layer, device, queue);
        layer.place(queue, area);
    }

    fn draw(&self, pipeline: &VideoPipelines, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        if self.feed.is_composited() {
            return true;
        }
        if let Some(layer) = pipeline.layers.get(&self.feed.id) {
            layer.draw(render_pass);
        }
        true
    }
}
