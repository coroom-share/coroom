use super::pipeline::{texture, write};
use crate::{PlanarImage, PlanarLayout as Layout, PresentImage};

pub(super) struct Planes {
    pub(super) layout: Layout,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) y: ::wgpu::Texture,
    pub(super) u: ::wgpu::Texture,
    pub(super) v: Option<::wgpu::Texture>,
}

pub(super) fn plane_fits(len: usize, stride: u32, row_bytes: u32, rows: u32) -> bool {
    rows > 0
        && stride >= row_bytes
        && len >= stride as usize * (rows as usize - 1) + row_bytes as usize
}

pub(super) fn planar_fits(image: &PlanarImage, width: u32, height: u32) -> bool {
    let extents = image.layout.plane_extents(width, height);
    width > 0
        && extents
            .iter()
            .zip(&image.planes)
            .take(image.layout.planes())
            .all(|(&(row, rows), region)| {
                image
                    .data
                    .len()
                    .checked_sub(region.offset)
                    .is_some_and(|left| plane_fits(left, region.stride, row, rows))
            })
}

pub(super) fn p010_to_nv12(
    y: &[u8],
    y_stride: u32,
    uv: &[u8],
    uv_stride: u32,
    (w, h): (u32, u32),
) -> (Vec<u8>, Vec<u8>) {
    let (cw, ch) = (w.div_ceil(2) as usize, h.div_ceil(2) as usize);
    let high = |plane: &[u8], stride: u32, words: usize, rows: usize| -> Vec<u8> {
        let mut out = Vec::with_capacity(words * rows);
        for row in plane.chunks(stride as usize).take(rows) {
            out.extend(
                row.as_chunks::<2>()
                    .0
                    .iter()
                    .take(words)
                    .map(|pair| pair[1]),
            );
        }
        out
    };
    (
        high(y, y_stride, w as usize, h as usize),
        high(uv, uv_stride, 2 * cw, ch),
    )
}

impl Planes {
    pub(super) fn new(device: &::wgpu::Device, layout: Layout, width: u32, height: u32) -> Self {
        let full = (width, height);
        let chroma = (width.div_ceil(2), height.div_ceil(2));
        let r8 = ::wgpu::TextureFormat::R8Unorm;
        let (y, u, v) = match layout {
            Layout::I444 => (
                texture(device, "coroom-y", r8, full),
                texture(device, "coroom-u", r8, full),
                Some(texture(device, "coroom-v", r8, full)),
            ),
            Layout::P010 => (
                texture(device, "coroom-y16", ::wgpu::TextureFormat::R16Unorm, full),
                texture(
                    device,
                    "coroom-uv16",
                    ::wgpu::TextureFormat::Rg16Unorm,
                    chroma,
                ),
                None,
            ),
            Layout::I420 => (
                texture(device, "coroom-y", r8, full),
                texture(device, "coroom-u", r8, chroma),
                Some(texture(device, "coroom-v", r8, chroma)),
            ),
            Layout::Nv12 => (
                texture(device, "coroom-y", r8, full),
                texture(device, "coroom-uv", ::wgpu::TextureFormat::Rg8Unorm, chroma),
                None,
            ),
        };
        Self {
            layout,
            width,
            height,
            y,
            u,
            v,
        }
    }

    fn write_yuv(&self, queue: &::wgpu::Queue, [y, u, v]: [(&[u8], u32); 3], chroma: (u32, u32)) {
        write(queue, &self.y, y.0, y.1, (self.width, self.height));
        write(queue, &self.u, u.0, u.1, chroma);
        if let Some(plane) = &self.v {
            write(queue, plane, v.0, v.1, chroma);
        }
    }

    fn write_p010_as_nv12(&self, queue: &::wgpu::Queue, y: (&[u8], u32), uv: (&[u8], u32)) {
        let (width, height) = (self.width, self.height);
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        let (y8, uv8) = p010_to_nv12(y.0, y.1, uv.0, uv.1, (width, height));
        write(queue, &self.y, &y8, width, (width, height));
        write(queue, &self.u, &uv8, 2 * cw, (cw, ch));
    }

    pub(super) fn write(&self, queue: &::wgpu::Queue, image: &PresentImage) {
        let full = (self.width, self.height);
        let half = (self.width.div_ceil(2), self.height.div_ceil(2));
        let none: (&[u8], u32) = (&[], 0);
        match image {
            PresentImage::Planar(image) => {
                let [y, u, v] = image.planes;
                let planes = [
                    (image.plane(0), y.stride),
                    (image.plane(1), u.stride),
                    (image.plane(2), v.stride),
                ];
                if image.layout == Layout::P010 && self.layout == Layout::Nv12 {
                    self.write_p010_as_nv12(queue, planes[0], planes[1]);
                } else {
                    let chroma = if image.layout == Layout::I444 {
                        full
                    } else {
                        half
                    };
                    self.write_yuv(queue, planes, chroma);
                }
            }
            PresentImage::I420 {
                y,
                u,
                v,
                y_stride,
                uv_stride,
            } => self.write_yuv(
                queue,
                [(y, *y_stride), (u, *uv_stride), (v, *uv_stride)],
                half,
            ),
            PresentImage::I444 {
                y,
                u,
                v,
                y_stride,
                uv_stride,
            } => self.write_yuv(
                queue,
                [(y, *y_stride), (u, *uv_stride), (v, *uv_stride)],
                full,
            ),
            PresentImage::Nv12 {
                y,
                uv,
                y_stride,
                uv_stride,
            } => self.write_yuv(queue, [(y, *y_stride), (uv, *uv_stride), none], half),
            PresentImage::P010 {
                y,
                uv,
                y_stride,
                uv_stride,
            } => {
                if self.layout == Layout::P010 {
                    self.write_yuv(queue, [(y, *y_stride), (uv, *uv_stride), none], half);
                } else {
                    self.write_p010_as_nv12(queue, (y, *y_stride), (uv, *uv_stride));
                }
            }
            PresentImage::Vulkan(_) | PresentImage::Gpu => {}
        }
    }
}
