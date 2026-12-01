use std::os::fd::AsRawFd;
#[cfg(target_os = "linux")]
use std::sync::Arc;

#[cfg(target_os = "linux")]
use rsmpeg::avutil::AVFrame;
#[cfg(target_os = "linux")]
use rsmpeg::ffi;

use crate::ffmpeg::hw::{AV_DRM_MAX_PLANES, AVDRMFrameDescriptor, AVDRMObjectDescriptor};
use crate::gpu::DmaBufImage;

pub(crate) fn drm_descriptor(image: &DmaBufImage) -> Result<AVDRMFrameDescriptor, String> {
    if image.planes.is_empty() || image.planes.len() > AV_DRM_MAX_PLANES {
        return Err(format!(
            "a DMA-BUF with {} planes does not fit in a DRM descriptor",
            image.planes.len()
        ));
    }
    let mut desc = AVDRMFrameDescriptor::default();
    let mut fds: Vec<i32> = Vec::new();
    for plane in &image.planes {
        let fd = plane.fd.as_raw_fd();
        if !fds.contains(&fd) {
            fds.push(fd);
            desc.objects[fds.len() - 1] = AVDRMObjectDescriptor {
                fd,
                size: object_size(&plane.fd),
                format_modifier: image.modifier,
            };
        }
    }
    desc.nb_objects = fds.len() as i32;
    desc.nb_layers = 1;
    let layer = &mut desc.layers[0];
    layer.format = image.fourcc;
    layer.nb_planes = image.planes.len() as i32;
    for (slot, plane) in layer.planes.iter_mut().zip(&image.planes) {
        let fd = plane.fd.as_raw_fd();
        slot.object_index = fds.iter().position(|known| *known == fd).unwrap_or(0) as i32;
        slot.offset = plane.offset as isize;
        slot.pitch = plane.stride as isize;
    }
    Ok(desc)
}

fn object_size(fd: &std::os::fd::OwnedFd) -> usize {
    use std::io::{Seek, SeekFrom};
    fd.try_clone()
        .ok()
        .map(std::fs::File::from)
        .and_then(|mut file| file.seek(SeekFrom::End(0)).ok())
        .and_then(|size| usize::try_from(size).ok())
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
pub(super) fn drm_frame(image: &Arc<DmaBufImage>) -> Result<AVFrame, String> {
    struct Owner {
        desc: AVDRMFrameDescriptor,
        _fds: Vec<std::os::fd::OwnedFd>,
    }

    unsafe extern "C" fn free_owner(opaque: *mut std::ffi::c_void, _data: *mut u8) {
        unsafe { drop(Box::from_raw(opaque.cast::<Owner>())) };
    }

    let planes = image
        .planes
        .iter()
        .map(|plane| {
            Ok(crate::gpu::DmaBufPlane {
                fd: plane
                    .fd
                    .try_clone()
                    .map_err(|err| format!("could not duplicate the DMA-BUF: {err}"))?,
                offset: plane.offset,
                stride: plane.stride,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let own = DmaBufImage {
        planes,
        modifier: image.modifier,
        fourcc: image.fourcc,
        width: image.width,
        height: image.height,
        keepalive: None,
    };
    let desc = drm_descriptor(&own)?;
    let owner = Box::into_raw(Box::new(Owner {
        desc,
        _fds: own.planes.into_iter().map(|plane| plane.fd).collect(),
    }));
    let mut frame = AVFrame::new();
    frame.set_format(ffi::AV_PIX_FMT_DRM_PRIME);
    frame.set_width(i32::try_from(image.width).unwrap_or(i32::MAX));
    frame.set_height(i32::try_from(image.height).unwrap_or(i32::MAX));
    unsafe {
        let data = std::ptr::addr_of_mut!((*owner).desc).cast::<u8>();
        let buffer = ffi::av_buffer_create(
            data,
            std::mem::size_of::<AVDRMFrameDescriptor>(),
            Some(free_owner),
            owner.cast(),
            0,
        );
        if buffer.is_null() {
            drop(Box::from_raw(owner));
            return Err("out of memory for the DRM descriptor".to_owned());
        }
        let raw = frame.as_mut_ptr();
        (*raw).buf[0] = buffer;
        (*raw).data[0] = data;
    }
    Ok(frame)
}
