use std::ops::Range;

use crate::Codec;

pub fn split_slices(codec: Codec, data: &[u8]) -> Vec<Range<usize>> {
    let units = match codec {
        Codec::H264 | Codec::Hevc => annex_b_units(data, codec),
        Codec::Av1 => obu_units(data),
    };
    match units {
        Some(units) if !units.is_empty() => group(&units, data.len()),
        _ => whole(data),
    }
}

fn whole(data: &[u8]) -> Vec<Range<usize>> {
    if data.is_empty() {
        Vec::new()
    } else {
        std::iter::once(0..data.len()).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Unit {
    start: usize,
    vcl: bool,
}

fn group(units: &[Unit], len: usize) -> Vec<Range<usize>> {
    let mut starts = Vec::new();
    let mut pending: Option<usize> = None;
    for unit in units {
        if unit.vcl {
            starts.push(pending.take().unwrap_or(unit.start));
        } else if pending.is_none() {
            pending = Some(unit.start);
        }
    }
    if starts.is_empty() {
        return std::iter::once(0..len).collect();
    }
    starts[0] = 0;
    let mut ranges: Vec<Range<usize>> = starts.windows(2).map(|pair| pair[0]..pair[1]).collect();
    if let Some(&last) = starts.last() {
        ranges.push(last..len);
    }
    ranges
}

fn annex_b_units(data: &[u8], codec: Codec) -> Option<Vec<Unit>> {
    let mut units = Vec::new();
    let mut at = 0;
    while let Some((start, header)) = next_start_code(data, at) {
        let byte = *data.get(header)?;
        let vcl = match codec {
            Codec::H264 => matches!(byte & 0x1F, 1..=5 | 20),
            Codec::Hevc => (byte >> 1) & 0x3F <= 31,
            Codec::Av1 => false,
        };
        units.push(Unit { start, vcl });
        at = header;
    }
    match units.first() {
        Some(first) if data[..first.start].iter().all(|&b| b == 0) => Some(units),
        _ => None,
    }
}

fn next_start_code(data: &[u8], from: usize) -> Option<(usize, usize)> {
    (from..data.len().saturating_sub(2))
        .find(|&i| data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1)
        .map(|i| {
            let start = if i > from && data[i - 1] == 0 {
                i - 1
            } else {
                i
            };
            (start, i + 3)
        })
}

#[cfg(test)]
const OBU_FRAME_HEADER: u8 = 3;
const OBU_TILE_GROUP: u8 = 4;
const OBU_FRAME: u8 = 6;
const OBU_TILE_LIST: u8 = 8;

fn obu_units(data: &[u8]) -> Option<Vec<Unit>> {
    let mut units = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let header = data[at];
        if header & 0x80 != 0 {
            return None;
        }
        let kind = (header >> 3) & 0x0F;
        let extension = header & 0x04 != 0;
        let has_size = header & 0x02 != 0;
        let mut cursor = at + 1 + usize::from(extension);
        let end = if has_size {
            let (size, used) = leb128(data.get(cursor..)?)?;
            cursor += used;
            cursor.checked_add(usize::try_from(size).ok()?)?
        } else {
            data.len()
        };
        if end > data.len() {
            return None;
        }
        let vcl = matches!(kind, OBU_TILE_GROUP | OBU_FRAME | OBU_TILE_LIST);
        units.push(Unit { start: at, vcl });
        at = end;
    }
    Some(units)
}

fn leb128(data: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0u64;
    for (i, &byte) in data.iter().take(8).enumerate() {
        value |= u64::from(byte & 0x7F) << (7 * i);
        if byte & 0x80 == 0 {
            return Some((value, i + 1));
        }
    }
    None
}

#[cfg(test)]
mod tests;
