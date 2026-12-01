use super::VideoPipeline;
use super::planes::{Planes, planar_fits, plane_fits};
use crate::{PlanarLayout as Layout, PresentFrame, PresentImage, RenderError};

impl VideoPipeline {
    fn warn_p010(&mut self) {
        if !std::mem::replace(&mut self.warned_p010, true) {
            eprintln!(
                "WARNING: the adapter has no 16-bit textures: 10-bit video is shown with 8 bits"
            );
        }
    }

    fn sixteen_bit_or_nv12(&mut self) -> Layout {
        if self.sixteen_bit {
            Layout::P010
        } else {
            self.warn_p010();
            Layout::Nv12
        }
    }

    fn texture_layout(&mut self, frame: &PresentFrame) -> Result<Layout, RenderError> {
        let (width, height) = (frame.width, frame.height);
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        let fits = |planes: &[(&Vec<u8>, u32, u32, u32)]| {
            width > 0
                && planes
                    .iter()
                    .all(|&(data, stride, row, rows)| plane_fits(data.len(), stride, row, rows))
        };
        let (fit, layout) = match &frame.image {
            PresentImage::Planar(image) => (planar_fits(image, width, height), image.layout),
            PresentImage::I420 {
                y,
                u,
                v,
                y_stride,
                uv_stride,
            } => (
                fits(&[
                    (y, *y_stride, width, height),
                    (u, *uv_stride, cw, ch),
                    (v, *uv_stride, cw, ch),
                ]),
                Layout::I420,
            ),
            PresentImage::Nv12 {
                y,
                uv,
                y_stride,
                uv_stride,
            } => (
                fits(&[(y, *y_stride, width, height), (uv, *uv_stride, 2 * cw, ch)]),
                Layout::Nv12,
            ),
            PresentImage::I444 {
                y,
                u,
                v,
                y_stride,
                uv_stride,
            } => (
                fits(&[
                    (y, *y_stride, width, height),
                    (u, *uv_stride, width, height),
                    (v, *uv_stride, width, height),
                ]),
                Layout::I444,
            ),
            PresentImage::P010 {
                y,
                uv,
                y_stride,
                uv_stride,
            } => (
                fits(&[
                    (y, *y_stride, 2 * width, height),
                    (uv, *uv_stride, 4 * cw, ch),
                ]),
                Layout::P010,
            ),
            PresentImage::Vulkan(_) | PresentImage::Gpu => {
                return Err(RenderError::Unsupported(
                    "this presenter does not import GPU images; the window presenter with the \
                     shared Vulkan device is needed"
                        .into(),
                ));
            }
        };
        if !fit {
            return Err(RenderError::Unsupported(format!(
                "{layout:?} planes inconsistent with {width}×{height}"
            )));
        }
        Ok(match layout {
            Layout::P010 => self.sixteen_bit_or_nv12(),
            layout => layout,
        })
    }

    pub(crate) fn upload(
        &mut self,
        device: &::wgpu::Device,
        queue: &::wgpu::Queue,
        frame: &PresentFrame,
    ) -> Result<(), RenderError> {
        let (width, height) = (frame.width, frame.height);
        let layout = self.texture_layout(frame)?;
        let was_imported = self.imported.take().is_some();
        let stale = self.planes.as_ref().is_none_or(|planes| {
            (planes.layout, planes.width, planes.height) != (layout, width, height)
        });
        if stale {
            self.planes = Some(Planes::new(device, layout, width, height));
        }
        if stale || was_imported {
            self.rebuild_bind_group(device);
        }
        let Some(planes) = self.planes.as_ref() else {
            return Err(RenderError::Backend("no video textures".into()));
        };
        planes.write(queue, &frame.image);
        self.frame_size = (width, height);
        self.color = frame.color;
        Ok(())
    }
}
