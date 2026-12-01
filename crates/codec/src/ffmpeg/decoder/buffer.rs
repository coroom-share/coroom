use rsmpeg::avcodec::AVPacket;
use rsmpeg::avutil::AVFrame;
use rsmpeg::ffi;

use crate::{CodecError, EncodedSlice};

pub(super) fn hw_sw_format(frame: &AVFrame) -> Result<ffi::AVPixelFormat, CodecError> {
    if frame.hw_frames_ctx.is_null() {
        return Err(CodecError::Backend(
            "GPU image without a frames context".into(),
        ));
    }
    Ok(unsafe { (*(*frame.hw_frames_ctx).data.cast::<ffi::AVHWFramesContext>()).sw_format })
}

unsafe extern "C" fn borrowed_free(_opaque: *mut std::ffi::c_void, _data: *mut u8) {}

pub(super) fn frame_over(frame: &mut AVFrame, buffer: &mut [u8]) -> Result<(), CodecError> {
    let size =
        i32::try_from(buffer.len()).map_err(|_| CodecError::Backend("image too large".into()))?;
    unsafe {
        let raw = frame.as_mut_ptr();
        let buf = ffi::av_buffer_create(
            buffer.as_mut_ptr(),
            buffer.len(),
            Some(borrowed_free),
            std::ptr::null_mut(),
            0,
        );
        if buf.is_null() {
            return Err(CodecError::Backend("out of memory for the image".into()));
        }
        (*raw).buf[0] = buf;
        let ret = ffi::av_image_fill_arrays(
            (*raw).data.as_mut_ptr(),
            (*raw).linesize.as_mut_ptr(),
            buffer.as_ptr(),
            (*raw).format,
            (*raw).width,
            (*raw).height,
            1,
        );
        if ret < 0 || ret > size {
            return Err(CodecError::Backend(
                "the image does not fit in the output buffer".into(),
            ));
        }
        (*raw).extended_data = (*raw).data.as_mut_ptr();
    }
    Ok(())
}

pub(super) fn packet_from(slices: &[EncodedSlice], pts: i64) -> Result<AVPacket, CodecError> {
    let len: usize = slices.iter().map(|slice| slice.data.len()).sum();
    let size = i32::try_from(len).map_err(|_| CodecError::Unsupported("frame too large".into()))?;
    let mut packet = AVPacket::new();
    unsafe {
        let raw = packet.as_mut_ptr();
        if ffi::av_new_packet(raw, size) < 0 {
            return Err(CodecError::Backend("out of memory for the packet".into()));
        }
        let mut at = (*raw).data;
        for slice in slices {
            std::ptr::copy_nonoverlapping(slice.data.as_ptr(), at, slice.data.len());
            at = at.add(slice.data.len());
        }
        (*raw).pts = pts;
        (*raw).dts = pts;
    }
    Ok(packet)
}
