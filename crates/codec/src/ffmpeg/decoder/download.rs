use std::sync::Arc;

use rsmpeg::avutil::AVFrame;
use rsmpeg::ffi;

use super::FfmpegDecoder;
use super::buffer::{frame_over, hw_sw_format};
use crate::ffmpeg::backend_error;
use crate::{CodecError, ColorSpace, PixelFormat, RawFrame};

type Planes<'a> = [(&'a [u8], usize); 3];

impl FfmpegDecoder {
    pub(super) fn download(
        &mut self,
        frame: &AVFrame,
        frame_id: u64,
    ) -> Result<RawFrame, CodecError> {
        let (Ok(width), Ok(height)) = (u32::try_from(frame.width), u32::try_from(frame.height))
        else {
            return Err(CodecError::Backend("image size out of range".into()));
        };
        let color = if frame.color_trc == ffi::AVCOL_TRC_SMPTE2084 {
            ColorSpace::HDR10
        } else {
            ColorSpace::SDR
        };
        let on_gpu = self.on_gpu(frame);
        let sw_format = if on_gpu {
            hw_sw_format(frame)?
        } else {
            frame.format
        };
        let (format, expected) = match sw_format {
            ffi::AV_PIX_FMT_YUV420P | ffi::AV_PIX_FMT_YUVJ420P => {
                (PixelFormat::I420, RawFrame::i420_len(width, height))
            }
            ffi::AV_PIX_FMT_NV12 => (PixelFormat::Nv12, RawFrame::nv12_len(width, height)),
            ffi::AV_PIX_FMT_YUV444P | ffi::AV_PIX_FMT_YUVJ444P => {
                (PixelFormat::I444, RawFrame::i444_len(width, height))
            }
            ffi::AV_PIX_FMT_P010LE => (PixelFormat::P010, RawFrame::p010_len(width, height)),
            ffi::AV_PIX_FMT_YUV420P10LE => (PixelFormat::P010, 0),
            other => {
                return Err(CodecError::Unsupported(format!(
                    "the decoder delivered an unsupported pixel format ({other})"
                )));
            }
        };
        let downloaded = if on_gpu {
            self.hw_frames += 1;
            Some(self.transfer(frame, sw_format)?)
        } else {
            self.sw_frames += 1;
            None
        };
        self.copies = 1;
        if sw_format == ffi::AV_PIX_FMT_YUV420P10LE {
            let planes = match &downloaded {
                Some(buffer) => compact_planes(buffer, width, height)?,
                None => frame_planes(frame, width, height)?,
            };
            let data = crate::convert::planar10_to_p010((width, height), planes)?;
            self.copies += 1;
            if let Some(buffer) = downloaded {
                self.pool.give(buffer);
            }
            return Ok(RawFrame::cpu(
                frame_id,
                (width, height),
                PixelFormat::P010,
                2 * width,
                data,
            )
            .with_color(color));
        }
        let data = match downloaded {
            Some(data) => data,
            None => {
                let len = frame
                    .image_get_buffer_size(1)
                    .map_err(|err| backend_error("image size", &err))?;
                let mut data = self.pool.take(len);
                frame
                    .image_copy_to_buffer(&mut data, 1)
                    .map_err(|err| backend_error("copying the image", &err))?;
                data
            }
        };
        if data.len() != expected {
            return Err(CodecError::Backend(
                "the decoder delivered incomplete planes".into(),
            ));
        }
        let stride = if format == PixelFormat::P010 {
            2 * width
        } else {
            width
        };
        Ok(
            RawFrame::cpu(frame_id, (width, height), format, stride, data)
                .with_color(color)
                .with_pool(Arc::clone(&self.pool)),
        )
    }

    fn transfer(
        &mut self,
        frame: &AVFrame,
        sw_format: ffi::AVPixelFormat,
    ) -> Result<Vec<u8>, CodecError> {
        let mut sw = AVFrame::new();
        sw.set_format(sw_format);
        sw.set_width(frame.width);
        sw.set_height(frame.height);
        let len = sw
            .image_get_buffer_size(1)
            .map_err(|err| backend_error("image size", &err))?;
        let mut buffer = self.pool.take(len);
        frame_over(&mut sw, &mut buffer)?;
        sw.hwframe_transfer_data(frame)
            .map_err(|err| backend_error("GPU download", &err))?;
        drop(sw);
        Ok(buffer)
    }
}

fn empty_plane() -> CodecError {
    CodecError::Backend("empty 10-bit plane".into())
}

fn compact_planes(buffer: &[u8], width: u32, height: u32) -> Result<Planes<'_>, CodecError> {
    let (cw, ch) = RawFrame::chroma_size(width, height);
    let y_len = 2 * width as usize * height as usize;
    let c_len = 2 * cw as usize * ch as usize;
    if buffer.len() < y_len + 2 * c_len {
        return Err(empty_plane());
    }
    Ok([
        (&buffer[..y_len], 2 * width as usize),
        (&buffer[y_len..y_len + c_len], 2 * cw as usize),
        (&buffer[y_len + c_len..y_len + 2 * c_len], 2 * cw as usize),
    ])
}

fn frame_planes(frame: &AVFrame, width: u32, height: u32) -> Result<Planes<'_>, CodecError> {
    let (_, ch) = RawFrame::chroma_size(width, height);
    let plane = |index: usize, rows: usize| -> Result<(&[u8], usize), CodecError> {
        let stride = usize::try_from(frame.linesize[index])
            .map_err(|_| CodecError::Backend("negative row stride".into()))?;
        if frame.data[index].is_null() || stride == 0 || rows == 0 {
            return Err(empty_plane());
        }
        let bytes = unsafe { std::slice::from_raw_parts(frame.data[index], stride * rows) };
        Ok((bytes, stride))
    };
    Ok([
        plane(0, height as usize)?,
        plane(1, ch as usize)?,
        plane(2, ch as usize)?,
    ])
}
