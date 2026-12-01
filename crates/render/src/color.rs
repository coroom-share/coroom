#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorMatrix {
    #[default]
    Bt709,
    Bt2020,
}

impl ColorMatrix {
    pub const fn coefficients(self) -> (f32, f32) {
        match self {
            ColorMatrix::Bt709 => (0.2126, 0.0722),
            ColorMatrix::Bt2020 => (0.2627, 0.0593),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColorInfo {
    pub matrix: ColorMatrix,
    pub full_range: bool,
    pub pq: bool,
}

impl ColorInfo {
    pub const SDR: ColorInfo = ColorInfo {
        matrix: ColorMatrix::Bt709,
        full_range: false,
        pq: false,
    };

    pub const HDR10: ColorInfo = ColorInfo {
        matrix: ColorMatrix::Bt2020,
        full_range: false,
        pq: true,
    };
}

impl Default for ColorInfo {
    fn default() -> Self {
        Self::SDR
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutputMode {
    Sdr,
    Hdr { headroom: f32 },
}

pub const SDR_WHITE_NITS: f32 = 203.0;

pub const TONE_KNEE: f32 = 0.9;

pub const BT2020_TO_BT709: [[f32; 3]; 3] = [
    [1.660_491, -0.587_641, -0.072_850],
    [-0.124_550, 1.132_9, -0.008_349],
    [-0.018_151, -0.100_579, 1.118_73],
];

pub fn yuv_to_rgb(color: ColorInfo, bits: u8, scale: f32) -> [[f32; 4]; 3] {
    let unit = f32::from(1u16 << (bits - 8));
    let max = f32::from(((1u32 << bits) - 1) as u16);
    let (ay, cy, ac, cc) = if color.full_range {
        (scale / max, 0.0, scale / max, -128.0 * unit / max)
    } else {
        (
            scale / (219.0 * unit),
            -16.0 / 219.0,
            scale / (224.0 * unit),
            -128.0 / 224.0,
        )
    };
    let (kr, kb) = color.matrix.coefficients();
    let kg = 1.0 - kr - kb;
    let r_cr = 2.0 * (1.0 - kr);
    let g_cb = -2.0 * kb * (1.0 - kb) / kg;
    let g_cr = -2.0 * kr * (1.0 - kr) / kg;
    let b_cb = 2.0 * (1.0 - kb);
    [
        [ay, 0.0, r_cr * ac, cy + r_cr * cc],
        [ay, g_cb * ac, g_cr * ac, cy + (g_cb + g_cr) * cc],
        [ay, b_cb * ac, 0.0, cy + b_cb * cc],
    ]
}

pub fn apply(m: &[[f32; 4]; 3], [y, u, v]: [f32; 3]) -> [f32; 3] {
    let row = |r: &[f32; 4]| r[0] * y + r[1] * u + r[2] * v + r[3];
    [row(&m[0]), row(&m[1]), row(&m[2])]
}

const PQ_M1: f32 = 2610.0 / 16384.0;
const PQ_M2: f32 = 2523.0 / 4096.0 * 128.0;
const PQ_C1: f32 = 3424.0 / 4096.0;
const PQ_C2: f32 = 2413.0 / 4096.0 * 32.0;
const PQ_C3: f32 = 2392.0 / 4096.0 * 32.0;

pub fn pq_to_nits(signal: f32) -> f32 {
    let e = signal.clamp(0.0, 1.0).powf(1.0 / PQ_M2);
    ((e - PQ_C1).max(0.0) / (PQ_C2 - PQ_C3 * e)).powf(1.0 / PQ_M1) * 10_000.0
}

pub fn linear_to_srgb(value: f32) -> f32 {
    let v = value.abs();
    let encoded = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    encoded.copysign(value)
}

pub fn srgb_to_linear(value: f32) -> f32 {
    let v = value.abs();
    let linear = if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    };
    linear.copysign(value)
}

pub fn tone_map(rgb: [f32; 3]) -> [f32; 3] {
    tone_map_peak(rgb, 1.0)
}

pub fn tone_map_peak(rgb: [f32; 3], peak: f32) -> [f32; 3] {
    let peak = peak.max(1.0);
    let [r, g, b] = rgb.map(|c| c.max(0.0) / peak);
    let top = r.max(g).max(b);
    if top <= TONE_KNEE {
        return [r * peak, g * peak, b * peak];
    }
    let t = (top - TONE_KNEE) / (1.0 - TONE_KNEE);
    let mapped = TONE_KNEE + (1.0 - TONE_KNEE) * t / (1.0 + t);
    let scale = mapped / top * peak;
    [r * scale, g * scale, b * scale]
}

pub fn output(rgb: [f32; 3], color: ColorInfo, mode: OutputMode) -> [f32; 3] {
    if !color.pq {
        return rgb.map(|c| c.clamp(0.0, 1.0));
    }
    let nits = rgb.map(pq_to_nits);
    let relative = nits.map(|n| n / SDR_WHITE_NITS);
    let [r, g, b] = relative;
    let m = &BT2020_TO_BT709;
    let linear = [
        m[0][0] * r + m[0][1] * g + m[0][2] * b,
        m[1][0] * r + m[1][1] * g + m[1][2] * b,
        m[2][0] * r + m[2][1] * g + m[2][2] * b,
    ];
    match mode {
        OutputMode::Sdr => tone_map(linear).map(|c| linear_to_srgb(c.min(1.0))),
        OutputMode::Hdr { headroom } => tone_map_peak(linear, headroom).map(linear_to_srgb),
    }
}

pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits >> 15) << 31;
    let exponent = u32::from((bits >> 10) & 0x1f);
    let mantissa = u32::from(bits & 0x3ff);
    let out = match (exponent, mantissa) {
        (0, 0) => sign,
        (0, m) => {
            let shift = m.leading_zeros() - 21;
            let m = (m << shift) & 0x3ff;
            sign | ((127 - 15 + 1 - shift) << 23) | (m << 13)
        }
        (0x1f, m) => sign | 0x7f80_0000 | (m << 13),
        (e, m) => sign | ((e + 127 - 15) << 23) | (m << 13),
    };
    f32::from_bits(out)
}
