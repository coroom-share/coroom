use crate::clip::Offered;

const MAX_PIXELS: usize = 64 * 1024 * 1024;

const BI_RGB: u32 = 0;

const BI_BITFIELDS: u32 = 3;

const HEADER: usize = 40;

const MASKS: std::ops::Range<usize> = HEADER..52;

struct Layout {
    width: usize,
    height: usize,
    top_down: bool,
    bits: usize,
    masks: [u32; 4],
    palette: Vec<u32>,
    start: usize,
    stride: usize,
}

#[derive(Clone, Copy)]
struct Channel {
    shift: u32,
    max: u32,
}

pub(super) fn is_whole(dib: &[u8]) -> bool {
    Layout::read(dib).is_some()
}

pub(super) fn decode(dib: &[u8]) -> Option<Offered> {
    let layout = Layout::read(dib)?;
    let pixels = dib.get(layout.start..)?;
    let [red, green, blue, alpha] = layout.masks.map(Channel::new);
    let mut data = Vec::with_capacity(layout.width * layout.height * 4);
    for y in 0..layout.height {
        let y = if layout.top_down {
            y
        } else {
            layout.height - 1 - y
        };
        let row = pixels.get(y * layout.stride..)?.get(..layout.stride)?;
        for x in 0..layout.width {
            let value = layout.pixel(row, x);
            data.extend([red, green, blue, alpha].map(|channel| channel.of(value)));
        }
    }
    let (rgba, _) = data.as_chunks_mut::<4>();
    if rgba.iter().all(|pixel| pixel[3] == 0) {
        rgba.iter_mut().for_each(|pixel| pixel[3] = 255);
    }
    Some(Offered::Rgba {
        width: u32::try_from(layout.width).ok()?,
        height: u32::try_from(layout.height).ok()?,
        data,
    })
}

impl Layout {
    fn read(dib: &[u8]) -> Option<Self> {
        let size = usize::try_from(word(dib, 0)?).ok()?;
        let width = usize::try_from(word(dib, 4)?.cast_signed()).ok()?;
        let signed = word(dib, 8)?.cast_signed();
        let height = usize::try_from(signed.unsigned_abs()).ok()?;
        let bits = usize::try_from(word(dib, 12)? >> 16).ok()?;
        let compression = word(dib, 16)?;
        let used = usize::try_from(word(dib, 32)?).ok()?;
        if size < HEADER || !(1..=MAX_PIXELS).contains(&(width * height)) {
            return None;
        }
        let [red, green, blue] = match (compression, bits) {
            (BI_RGB, 16) => [0x7C00, 0x03E0, 0x001F],
            (BI_RGB, 1 | 4 | 8 | 24 | 32) => [0x00FF_0000, 0x0000_FF00, 0x0000_00FF],
            (BI_BITFIELDS, 16 | 32) => [word(dib, 40)?, word(dib, 44)?, word(dib, 48)?],
            _ => return None,
        };
        let alpha = if size >= MASKS.end + 4 {
            word(dib, MASKS.end)?
        } else {
            0
        };
        let colours = match used {
            0 if bits <= 8 => 1 << bits,
            used => used,
        };
        let stride = (width * bits).div_ceil(32) * 4;
        let end = |table: usize| table + colours * 4 + stride * height;
        let mut table = size;
        if compression == BI_BITFIELDS {
            table = table.max(MASKS.end);
            let after = table + MASKS.len();
            let repeated = dib.get(table..after) == dib.get(MASKS);
            if repeated && size < MASKS.end {
                return None;
            }
            if repeated && dib.len() >= end(after) {
                table = after;
            }
        }
        if dib.len() < end(table) {
            return None;
        }
        Some(Self {
            width,
            height,
            top_down: signed < 0,
            bits,
            masks: [red, green, blue, alpha],
            palette: (0..colours)
                .map(|index| word(dib, table + index * 4))
                .collect::<Option<_>>()?,
            start: table + colours * 4,
            stride,
        })
    }

    fn pixel(&self, row: &[u8], x: usize) -> u32 {
        let byte = |at: usize| row.get(at).copied().map_or(0, u32::from);
        match self.bits {
            32 => word(row, x * 4).unwrap_or(0),
            24 => byte(x * 3) | (byte(x * 3 + 1) << 8) | (byte(x * 3 + 2) << 16),
            16 => byte(x * 2) | (byte(x * 2 + 1) << 8),
            bits => {
                let shift = 8 - bits - x * bits % 8;
                let index = (byte(x * bits / 8) >> shift) & ((1 << bits) - 1);
                let colour = self.palette.get(index as usize);
                colour.map_or(0, |colour| colour & 0x00FF_FFFF)
            }
        }
    }
}

impl Channel {
    fn new(mask: u32) -> Self {
        let shift = mask.trailing_zeros() % 32;
        Self {
            shift,
            max: mask >> shift,
        }
    }

    fn of(self, value: u32) -> u8 {
        let value = (value >> self.shift) & self.max;
        match self.max {
            0 => 0,
            255 => value as u8,
            max => ((u64::from(value) * 255 + u64::from(max) / 2) / u64::from(max)) as u8,
        }
    }
}

fn word(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}
