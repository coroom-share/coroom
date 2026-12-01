use std::fmt;

use rsmpeg::avcodec::AVCodecContext;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateControl {
    pub bit_rate: i64,
    pub max_rate: i64,
    pub buffer_bits: i32,
    pub mode: Option<String>,
}

impl fmt::Display for RateControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.bit_rate <= 0 {
            return f
                .write_str("no rate control (fixed QP): the bitrate did not reach the encoder");
        }
        match &self.mode {
            Some(mode) => write!(f, "{} ", mode.to_uppercase())?,
            None => f.write_str("rate ")?,
        }
        write!(f, "{} kbit/s", self.bit_rate / 1000)?;
        if self.max_rate > 0 && self.max_rate != self.bit_rate {
            write!(f, " (max. {} kbit/s)", self.max_rate / 1000)?;
        }
        if self.buffer_bits > 0 {
            write!(f, ", VBV {} kbit", i64::from(self.buffer_bits) / 1000)?;
        }
        Ok(())
    }
}

pub(super) fn read_rate_control(
    ctx: &AVCodecContext,
    options: &[(&str, String)],
    unused: &[String],
) -> RateControl {
    let (bit_rate, max_rate, buffer_bits) = unsafe {
        let raw = ctx.as_ptr();
        ((*raw).bit_rate, (*raw).rc_max_rate, (*raw).rc_buffer_size)
    };
    let mode = options
        .iter()
        .find(|(key, _)| matches!(*key, "rc_mode" | "rc"))
        .filter(|(key, _)| !unused.iter().any(|u| u == key))
        .map(|(_, value)| value.clone());
    RateControl {
        bit_rate,
        max_rate,
        buffer_bits,
        mode,
    }
}
