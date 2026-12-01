use super::*;

impl Compositor {
    pub(crate) fn make_ui_texture(&self, inner: &Inner, size: (u32, u32)) -> UiTexture {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("coroom-interfaz"),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: inner.render_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = inner.blit.bind(&self.device, &view);
        UiTexture {
            _texture: texture,
            view,
            bind_group,
            size,
            drawn: false,
        }
    }

    pub(crate) fn composite(&self, inner: &mut Inner, before_present: Option<impl FnOnce()>) {
        if inner.outdated {
            self.configure(inner);
            inner.outdated = false;
        }
        if inner.rejected {
            return;
        }
        let frame = match acquire(&inner.surface, &self.device, &inner.config) {
            Ok(Acquired::Frame(frame)) => frame,
            Ok(Acquired::Skip) => return,
            Err(err @ RenderError::SurfaceRejected(_)) => {
                inner.reject(&err);
                return;
            }
            Err(err) => {
                tracing::warn!(error = %err, "could not draw the window");
                inner.outdated = true;
                return;
            }
        };
        let _order = self.submit_lock();
        inner.feeds.retain(|weak| weak.strong_count() > 0);
        let feeds: Vec<Arc<VideoFeed>> = inner.feeds.iter().filter_map(Weak::upgrade).collect();
        let render_format = inner.render_format;
        let hdr = inner.hdr.is_some();
        let mut shown: Vec<u64> = Vec::with_capacity(feeds.len());
        for feed in &feeds {
            let Some(area) = feed.area() else {
                continue;
            };
            let layer = inner
                .layers
                .entry(feed.id())
                .or_insert_with(|| VideoLayer::new(&self.device, &self.queue, render_format));
            if hdr && render_format == HDR_FORMAT {
                layer.set_output(coroom_render::OutputMode::Hdr {
                    headroom: crate::ui::video::hdr_headroom(),
                });
            }
            feed.prepare(layer, &self.device, &self.queue);
            if layer.frame_size().is_none() {
                continue;
            }
            layer.place(&self.queue, area);
            shown.push(feed.id());
        }
        let surface_view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(if hdr {
                inner.config.format
            } else {
                render_format
            }),
            ..Default::default()
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("coroom-compositor"),
            });
        {
            let size = (inner.config.width, inner.config.height);
            let target = match inner.hdr.as_mut() {
                Some((output, _)) => output.target(&self.device, size).clone(),
                None => surface_view.clone(),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("coroom-compositor"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(inner.background),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for id in &shown {
                if let Some(layer) = inner.layers.get(id) {
                    layer.draw(&mut pass);
                }
            }
            if let Some(ui) = inner.ui.as_ref().filter(|ui| ui.drawn && ui.size == size) {
                inner.blit.draw(&mut pass, &ui.bind_group);
            }
        }
        if let Some((output, _)) = inner.hdr.as_ref() {
            output.composite(&mut encoder, &surface_view);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(before_present) = before_present {
            before_present();
        }
        self.queue.present(frame);
        inner.presented += 1;
        inner.ui_pending = false;
        for feed in &feeds {
            feed.commit_shown();
        }
    }
}
