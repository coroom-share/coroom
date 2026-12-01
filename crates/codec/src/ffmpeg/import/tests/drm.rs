#[cfg(target_os = "linux")]
use std::sync::Arc;

use crate::ffmpeg::import::drm::drm_descriptor;
#[cfg(target_os = "linux")]
use crate::ffmpeg::import::drm::drm_frame;

#[test]
fn drm_descriptors_come_from_the_planes() {
    use std::os::fd::{AsRawFd, OwnedFd};

    use crate::gpu::{DRM_FORMAT_XRGB8888, DmaBufImage, DmaBufPlane};

    let file = tempfile_with(4096);
    let fd: OwnedFd = file.into();
    let raw = fd.as_raw_fd();
    let image = DmaBufImage {
        planes: vec![DmaBufPlane {
            fd,
            offset: 0,
            stride: 256 * 4,
        }],
        modifier: 0x0100_0000_0000_0001,
        fourcc: DRM_FORMAT_XRGB8888,
        width: 256,
        height: 4,
        keepalive: None,
    };
    let desc = drm_descriptor(&image).expect("descriptor");
    assert_eq!(desc.nb_objects, 1);
    assert_eq!(desc.objects[0].fd, raw);
    assert_eq!(desc.objects[0].size, 4096, "object lseek");
    assert_eq!(desc.objects[0].format_modifier, 0x0100_0000_0000_0001);
    assert_eq!(desc.nb_layers, 1);
    assert_eq!(desc.layers[0].format, DRM_FORMAT_XRGB8888);
    assert_eq!(desc.layers[0].nb_planes, 1);
    assert_eq!(desc.layers[0].planes[0].pitch, 1024);
    assert_eq!(desc.layers[0].planes[0].object_index, 0);

    let a: OwnedFd = tempfile_with(100).into();
    let b: OwnedFd = tempfile_with(50).into();
    let image = DmaBufImage {
        planes: vec![
            DmaBufPlane {
                fd: a,
                offset: 0,
                stride: 64,
            },
            DmaBufPlane {
                fd: b,
                offset: 16,
                stride: 64,
            },
        ],
        modifier: crate::gpu::DRM_FORMAT_MOD_LINEAR,
        fourcc: crate::gpu::fourcc(b"NV12"),
        width: 64,
        height: 1,
        keepalive: None,
    };
    let desc = drm_descriptor(&image).expect("descriptor");
    assert_eq!(desc.nb_objects, 2);
    assert_eq!(desc.layers[0].planes[1].object_index, 1);
    assert_eq!(desc.layers[0].planes[1].offset, 16);
    assert_eq!((desc.objects[0].size, desc.objects[1].size), (100, 50));

    let empty = DmaBufImage {
        planes: Vec::new(),
        ..image
    };
    assert!(drm_descriptor(&empty).is_err());
}

#[cfg(target_os = "linux")]
#[test]
fn the_drm_frame_does_not_hold_the_capture_buffer() {
    use std::os::fd::{AsRawFd, OwnedFd};

    use crate::gpu::{DRM_FORMAT_XRGB8888, DmaBufImage, DmaBufPlane};

    let keepalive: crate::gpu::KeepAlive = Arc::new(());
    let fd: OwnedFd = tempfile_with(4096).into();
    let raw = fd.as_raw_fd();
    let image = Arc::new(DmaBufImage {
        planes: vec![DmaBufPlane {
            fd,
            offset: 0,
            stride: 256 * 4,
        }],
        modifier: 0,
        fourcc: DRM_FORMAT_XRGB8888,
        width: 256,
        height: 4,
        keepalive: Some(Arc::clone(&keepalive)),
    });
    let frame = drm_frame(&image).expect("DRM frame");
    assert_eq!(
        Arc::strong_count(&keepalive),
        2,
        "only the image and the test"
    );
    drop(image);
    assert_eq!(Arc::strong_count(&keepalive), 1, "released with the image");
    let desc = unsafe { &*(frame.data[0] as *const crate::ffmpeg::hw::AVDRMFrameDescriptor) };
    assert_ne!(desc.objects[0].fd, raw);
    assert_eq!(desc.objects[0].size, 4096, "the duplicate stays open");
}

fn tempfile_with(len: u64) -> std::fs::File {
    let dir = std::env::temp_dir();
    let path = dir.join(format!(
        "coroom-dmabuf-{}-{len}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(&path)
        .expect("temporary file");
    let _ = std::fs::remove_file(&path);
    file.set_len(len).expect("size");
    file
}
