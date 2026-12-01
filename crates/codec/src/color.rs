use std::fmt;

mod half;
mod transfer;

pub use half::{f16_to_f32, f32_to_f16};
pub use transfer::{
    BT709_TO_BT2020, BT2020_TO_BT709, PQ_MAX_NITS, SCRGB_NITS, SDR_WHITE_NITS, TONE_KNEE,
    linear_to_srgb, mul3, pq_from_nits, pq_to_nits, srgb_to_linear, tone_map,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Matrix {
    Bt709,
    Bt2020,
}

impl Matrix {
    pub const fn coefficients(self) -> (f32, f32) {
        match self {
            Matrix::Bt709 => (0.2126, 0.0722),
            Matrix::Bt2020 => (0.2627, 0.0593),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Range {
    Limited,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Transfer {
    Sdr,
    Pq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColorSpace {
    pub matrix: Matrix,
    pub range: Range,
    pub transfer: Transfer,
}

impl ColorSpace {
    pub const SDR: ColorSpace = ColorSpace {
        matrix: Matrix::Bt709,
        range: Range::Limited,
        transfer: Transfer::Sdr,
    };

    pub const HDR10: ColorSpace = ColorSpace {
        matrix: Matrix::Bt2020,
        range: Range::Limited,
        transfer: Transfer::Pq,
    };

    pub const fn is_hdr(self) -> bool {
        matches!(self.transfer, Transfer::Pq)
    }
}

impl Default for ColorSpace {
    fn default() -> Self {
        Self::SDR
    }
}

impl fmt::Display for ColorSpace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let matrix = match self.matrix {
            Matrix::Bt709 => "BT.709",
            Matrix::Bt2020 => "BT.2020",
        };
        let range = match self.range {
            Range::Limited => "limited range",
            Range::Full => "full range",
        };
        match self.transfer {
            Transfer::Sdr => write!(f, "{matrix} SDR, {range}"),
            Transfer::Pq => write!(f, "{matrix} PQ (HDR10), {range}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Chroma {
    #[default]
    Yuv420,
    Yuv444,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: Chroma,
    pub color: ColorSpace,
}

impl VideoFormat {
    pub const SDR_420: VideoFormat = VideoFormat {
        chroma: Chroma::Yuv420,
        color: ColorSpace::SDR,
    };

    pub const SDR_444: VideoFormat = VideoFormat {
        chroma: Chroma::Yuv444,
        color: ColorSpace::SDR,
    };

    pub const HDR10_420: VideoFormat = VideoFormat {
        chroma: Chroma::Yuv420,
        color: ColorSpace::HDR10,
    };

    pub const fn bit_depth(self) -> u8 {
        if self.color.is_hdr() { 10 } else { 8 }
    }

    pub const fn is_hdr(self) -> bool {
        self.color.is_hdr()
    }

    pub fn is_default(self) -> bool {
        self == Self::SDR_420
    }
}

impl fmt::Display for VideoFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let chroma = match self.chroma {
            Chroma::Yuv420 => "4:2:0",
            Chroma::Yuv444 => "4:4:4",
        };
        if self.is_hdr() {
            write!(f, "{chroma} HDR10 10 bits")
        } else {
            write!(f, "{chroma} SDR")
        }
    }
}
