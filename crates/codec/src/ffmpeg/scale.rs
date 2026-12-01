mod reducer;
#[cfg(test)]
mod tests;
mod view;

use std::os::raw::{c_int, c_uint};
use std::ptr::NonNull;
use std::time::Instant;

use rsmpeg::avutil::AVFrame;
use rsmpeg::ffi;

pub(crate) use reducer::I420Reducer;
pub(crate) use view::tag_color;

use crate::{CodecError, CpuScale, RawFrame};

const FLAGS: ffi::SwsFlags = ffi::SWS_AREA | ffi::SWS_ACCURATE_RND;

const MAX_THREADS: usize = 8;

pub(crate) struct Scaler {
    ctx: NonNull<ffi::SwsContext>,
    src: AVFrame,
    last: Option<CpuScale>,
}

unsafe impl Send for Scaler {}

impl std::fmt::Debug for Scaler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scaler")
            .field("last", &self.last)
            .finish_non_exhaustive()
    }
}

impl Scaler {
    pub(crate) fn new() -> Result<Self, CodecError> {
        let raw = unsafe { ffi::sws_alloc_context() };
        let ctx = NonNull::new(raw)
            .ok_or_else(|| CodecError::Backend("out of memory for the scaling context".into()))?;
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(MAX_THREADS);
        unsafe {
            (*ctx.as_ptr()).flags = FLAGS as c_uint;
            (*ctx.as_ptr()).threads = c_int::try_from(threads).unwrap_or(1);
        }
        Ok(Self {
            ctx,
            src: AVFrame::new(),
            last: None,
        })
    }

    pub(crate) fn scale(&mut self, frame: &RawFrame, dst: &mut AVFrame) -> Result<(), CodecError> {
        view::view(&mut self.src, frame)?;
        let result = self.run(dst, (frame.width, frame.height));
        view::clear_view(&mut self.src);
        result
    }

    pub(crate) fn scale_frame(
        &mut self,
        src: &AVFrame,
        dst: &mut AVFrame,
    ) -> Result<(), CodecError> {
        let from = (
            u32::try_from(src.width).unwrap_or(0),
            u32::try_from(src.height).unwrap_or(0),
        );
        let started = Instant::now();
        let ret =
            unsafe { ffi::sws_scale_frame(self.ctx.as_ptr(), dst.as_mut_ptr(), src.as_ptr()) };
        self.finish(ret, started, from, dst)
    }

    fn run(&mut self, dst: &mut AVFrame, from: (u32, u32)) -> Result<(), CodecError> {
        let to = (dst.width, dst.height);
        debug_assert!(
            (from.0, from.1) != (to.0 as u32, to.1 as u32) || dst.format != self.src.format,
            "scaling is never called with nothing to change (sws would return references to the \
             input)"
        );
        let started = Instant::now();
        let ret =
            unsafe { ffi::sws_scale_frame(self.ctx.as_ptr(), dst.as_mut_ptr(), self.src.as_ptr()) };
        self.finish(ret, started, from, dst)
    }

    fn finish(
        &mut self,
        ret: c_int,
        started: Instant,
        from: (u32, u32),
        dst: &AVFrame,
    ) -> Result<(), CodecError> {
        if ret < 0 {
            return Err(CodecError::Backend(format!(
                "CPU scaling (libswscale): {}",
                super::describe_code(ret)
            )));
        }
        self.last = Some(CpuScale {
            from,
            to: (
                u32::try_from(dst.width).unwrap_or(0),
                u32::try_from(dst.height).unwrap_or(0),
            ),
            took: started.elapsed(),
        });
        Ok(())
    }

    pub(crate) fn last(&self) -> Option<CpuScale> {
        self.last
    }

    pub(crate) fn clear_last(&mut self) {
        self.last = None;
    }
}

impl Drop for Scaler {
    fn drop(&mut self) {
        let mut ctx = self.ctx.as_ptr();
        unsafe { ffi::sws_free_context(&mut ctx) };
    }
}
