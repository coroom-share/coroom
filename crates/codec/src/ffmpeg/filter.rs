use std::ffi::{CStr, CString};
use std::ptr::{self, NonNull};

use rsmpeg::avutil::{AVFrame, AVHWFramesContext};
use rsmpeg::ffi;

use super::describe_code;

pub(crate) struct HwFilter {
    graph: NonNull<ffi::AVFilterGraph>,
    src: *mut ffi::AVFilterContext,
    sink: *mut ffi::AVFilterContext,
    chain: String,
}

unsafe impl Send for HwFilter {}

impl std::fmt::Debug for HwFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HwFilter")
            .field("chain", &self.chain)
            .finish_non_exhaustive()
    }
}

fn check(what: &str, ret: i32) -> Result<(), String> {
    if ret < 0 {
        Err(format!("{what}: {}", describe_code(ret)))
    } else {
        Ok(())
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn exists(name: &CStr) -> bool {
    unsafe { !ffi::avfilter_get_by_name(name.as_ptr()).is_null() }
}

fn filter(name: &CStr) -> Result<*const ffi::AVFilter, String> {
    let filter = unsafe { ffi::avfilter_get_by_name(name.as_ptr()) };
    if filter.is_null() {
        Err(format!(
            "this FFmpeg build has no {} filter",
            name.to_string_lossy()
        ))
    } else {
        Ok(filter)
    }
}

impl HwFilter {
    pub(crate) fn new(
        frames: &AVHWFramesContext,
        format: ffi::AVPixelFormat,
        (width, height): (u32, u32),
        chain: &str,
    ) -> Result<Self, String> {
        let chain_c = CString::new(chain).map_err(|_| "invalid filter chain".to_owned())?;
        let graph = NonNull::new(unsafe { ffi::avfilter_graph_alloc() })
            .ok_or_else(|| "out of memory for the filter graph".to_owned())?;
        let mut this = Self {
            graph,
            src: ptr::null_mut(),
            sink: ptr::null_mut(),
            chain: chain.to_owned(),
        };
        let buffer = filter(c"buffer")?;
        let buffersink = filter(c"buffersink")?;
        this.src = unsafe {
            ffi::avfilter_graph_alloc_filter(this.graph.as_ptr(), buffer, c"input".as_ptr())
        };
        if this.src.is_null() {
            return Err("could not create the graph input".to_owned());
        }
        unsafe {
            let params = ffi::av_buffersrc_parameters_alloc();
            if params.is_null() {
                return Err("out of memory for the graph parameters".to_owned());
            }
            (*params).format = format;
            (*params).width = i32::try_from(width).unwrap_or(i32::MAX);
            (*params).height = i32::try_from(height).unwrap_or(i32::MAX);
            (*params).time_base = ffi::AVRational { num: 1, den: 1000 };
            (*params).hw_frames_ctx = frames.as_ptr() as *mut ffi::AVBufferRef;
            (*params).color_space = ffi::AVCOL_SPC_BT709;
            (*params).color_range = ffi::AVCOL_RANGE_JPEG;
            let ret = ffi::av_buffersrc_parameters_set(this.src, params);
            ffi::av_free(params.cast());
            check("graph input parameters", ret)?;
            check("graph input", ffi::avfilter_init_str(this.src, ptr::null()))?;
            check(
                "graph output",
                ffi::avfilter_graph_create_filter(
                    &mut this.sink,
                    buffersink,
                    c"output".as_ptr(),
                    ptr::null(),
                    ptr::null_mut(),
                    this.graph.as_ptr(),
                ),
            )?;
        }
        this.link(&chain_c)?;
        check("graph configuration", unsafe {
            ffi::avfilter_graph_config(this.graph.as_ptr(), ptr::null_mut())
        })
        .map_err(|err| format!("{err} (chain \"{chain}\")"))?;
        Ok(this)
    }

    fn link(&mut self, chain: &CStr) -> Result<(), String> {
        unsafe {
            let mut outputs = ffi::avfilter_inout_alloc();
            let mut inputs = ffi::avfilter_inout_alloc();
            let ret = if outputs.is_null() || inputs.is_null() {
                ffi::AVERROR(ffi::ENOMEM)
            } else {
                (*outputs).name = ffi::av_strdup(c"in".as_ptr());
                (*outputs).filter_ctx = self.src;
                (*outputs).pad_idx = 0;
                (*outputs).next = ptr::null_mut();
                (*inputs).name = ffi::av_strdup(c"out".as_ptr());
                (*inputs).filter_ctx = self.sink;
                (*inputs).pad_idx = 0;
                (*inputs).next = ptr::null_mut();
                ffi::avfilter_graph_parse_ptr(
                    self.graph.as_ptr(),
                    chain.as_ptr(),
                    &mut inputs,
                    &mut outputs,
                    ptr::null_mut(),
                )
            };
            ffi::avfilter_inout_free(&mut inputs);
            ffi::avfilter_inout_free(&mut outputs);
            check("filter chain", ret)
        }
    }

    pub(crate) fn output_frames(&self) -> Option<AVHWFramesContext> {
        let raw = unsafe {
            let borrowed = ffi::av_buffersink_get_hw_frames_ctx(self.sink);
            if borrowed.is_null() {
                return None;
            }
            ffi::av_buffer_ref(borrowed)
        };
        NonNull::new(raw).map(|raw| unsafe { AVHWFramesContext::from_raw(raw) })
    }

    pub(crate) fn run(&mut self, frame: &mut AVFrame) -> Result<Vec<AVFrame>, String> {
        let flags = super::BUFFERSRC_KEEP_PUSH;
        check("graph input", unsafe {
            ffi::av_buffersrc_add_frame_flags(self.src, frame.as_mut_ptr(), flags)
        })?;
        let mut out = Vec::new();
        loop {
            let mut next = AVFrame::new();
            let ret = unsafe { ffi::av_buffersink_get_frame(self.sink, next.as_mut_ptr()) };
            if ret == ffi::AVERROR(ffi::EAGAIN) || ret == ffi::AVERROR_EOF {
                return Ok(out);
            }
            check("graph output", ret)?;
            out.push(next);
        }
    }
}

impl Drop for HwFilter {
    fn drop(&mut self) {
        let mut graph = self.graph.as_ptr();
        unsafe { ffi::avfilter_graph_free(&mut graph) };
    }
}
