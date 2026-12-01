use super::*;

pub(crate) struct VulkanBridge(Arc<dyn VulkanFrameAccess>);

impl ExternalVulkanImage for VulkanBridge {
    fn lock(&self) -> ExternalImageState {
        let state = self.0.lock();
        ExternalImageState {
            image: state.image,
            layout: state.layout,
            access: state.access,
            semaphore: state.semaphore,
            semaphore_value: state.semaphore_value,
            queue_family: state.queue_family,
        }
    }

    fn unlock(&self, update: Option<ExternalImageUpdate>) {
        self.0.unlock(update.map(|update| VulkanFrameUpdate {
            layout: update.layout,
            access: update.access,
            semaphore_value: update.semaphore_value,
            queue_family: update.queue_family,
        }));
    }
}

pub(crate) struct PoolBridge(Arc<BufferPool>);

impl Recycle for PoolBridge {
    fn recycle(&self, buffer: Vec<u8>) {
        self.0.give(buffer);
    }
}

pub fn decode_output_for(share: Option<Arc<VulkanDeviceShare>>) -> DecodeOutput {
    match share {
        Some(share) => {
            tracing::info!(
                "received video: with Vulkan Video it is decoded on the window's device, without a copy; video extensions the driver offers and that device does not enable: {}",
                coroom_render::wgpu::unused_label(&share.unused_video_extensions)
            );
            DecodeOutput::Gpu {
                vulkan: Some(Arc::new(to_shared_device(&share))),
            }
        }
        None => {
            tracing::info!(
                "received video: copied to memory to present it (no shared Vulkan device, or COROOM_ZERO_COPY=0)"
            );
            DecodeOutput::Cpu
        }
    }
}

pub fn to_shared_device(share: &Arc<VulkanDeviceShare>) -> SharedVulkanDevice {
    SharedVulkanDevice {
        get_instance_proc_addr: share.get_instance_proc_addr,
        instance: share.instance,
        physical_device: share.physical_device,
        device: share.device,
        instance_extensions: share.instance_extensions.clone(),
        device_extensions: share.device_extensions.clone(),
        queue_families: share
            .queue_families
            .iter()
            .map(|family| SharedQueueFamily {
                index: family.index,
                count: family.count,
                flags: family.flags,
                video_caps: family.video_caps,
            })
            .collect(),
        features: SharedFeatures {
            timeline_semaphore: share.timeline_semaphore,
            synchronization2: share.synchronization2,
            sampler_ycbcr_conversion: share.sampler_ycbcr_conversion,
        },
        keepalive: Arc::clone(share) as Arc<dyn std::any::Any + Send + Sync>,
    }
}

pub fn to_color_info(color: ColorSpace) -> ColorInfo {
    ColorInfo {
        matrix: match color.matrix {
            Matrix::Bt709 => ColorMatrix::Bt709,
            Matrix::Bt2020 => ColorMatrix::Bt2020,
        },
        full_range: color.range == Range::Full,
        pq: color.transfer == Transfer::Pq,
    }
}

pub fn to_present_frame(frame: RawFrame) -> Result<PresentFrame, SinkError> {
    let color = to_color_info(frame.color);
    if frame.format == PixelFormat::Gpu {
        let image = match &frame.gpu {
            Some(GpuImage::Vulkan(image)) => PresentImage::Vulkan(VulkanFrame {
                width: image.width,
                height: image.height,
                image_width: image.image_width,
                image_height: image.image_height,
                format: image.format,
                device: image.device,
                image: Arc::new(VulkanBridge(Arc::clone(&image.access))),
            }),
            Some(GpuImage::Opaque(_)) => PresentImage::Gpu,
            other => {
                return Err(SinkError(format!(
                    "the presentation does not take {} images",
                    other.as_ref().map_or("empty", |image| image.kind())
                )));
            }
        };
        return Ok(PresentFrame {
            frame_id: frame.frame_id,
            width: frame.width,
            height: frame.height,
            image,
            color,
        });
    }
    let layout = match frame.format {
        PixelFormat::I420 => PlanarLayout::I420,
        PixelFormat::Nv12 => PlanarLayout::Nv12,
        PixelFormat::I444 => PlanarLayout::I444,
        PixelFormat::P010 => PlanarLayout::P010,
        other => {
            return Err(SinkError(format!(
                "expected I420, NV12, I444 or packed P010 and got {other:?}"
            )));
        }
    };
    let extents = layout.plane_extents(frame.width, frame.height);
    let row = extents[0].0;
    if frame.stride < row {
        return Err(SinkError(format!(
            "row of {} bytes too short for {:?}",
            frame.stride, frame.format
        )));
    }
    let chroma_len: usize = extents[1..]
        .iter()
        .map(|&(row, rows)| row as usize * rows as usize)
        .sum();
    let y_len = frame.stride as usize * frame.height as usize;
    if frame.data.len() < y_len + chroma_len {
        return Err(SinkError("incomplete video planes".into()));
    }
    let RawFrame {
        frame_id,
        width,
        height,
        stride,
        data,
        pool,
        ..
    } = frame;
    let buffer = match pool {
        Some(pool) => PlaneBuffer::recycled(data, Arc::new(PoolBridge(pool))),
        None => PlaneBuffer::new(data),
    };
    Ok(PresentFrame {
        frame_id,
        width,
        height,
        image: PresentImage::Planar(PlanarImage::compact(layout, width, height, stride, buffer)),
        color,
    })
}

pub fn to_cursor_image(shape: &CursorShape) -> CursorImage {
    CursorImage {
        id: shape.shape_id,
        width: shape.width,
        height: shape.height,
        hotspot_x: shape.hotspot_x,
        hotspot_y: shape.hotspot_y,
        rgba: shape.rgba.clone(),
    }
}
