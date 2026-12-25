use super::film::Film;
use super::frames::is_gif;
use super::limits::{GIF_MAX_BYTES, GIF_MAX_PIXELS, MAX_SIDE, STILL_MAX_BYTES, STILL_MAX_PIXELS};
use super::{Format, PictureError};

type Size = (u16, u16);

const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR";

const JPEG_START: &[u8] = b"\xff\xd8\xff\xe0\0\x10JFIF\0";

const JFIF_BYTES: usize = 20;

const JPEG_HEAD_MAX_BYTES: usize = 1024;

pub fn probe(bytes: &[u8]) -> Result<(Format, u16, u16), PictureError> {
    let (format, most) = if bytes.starts_with(PNG_START) {
        (Format::Png, STILL_MAX_BYTES)
    } else if bytes.starts_with(JPEG_START) {
        (Format::Jpeg, STILL_MAX_BYTES)
    } else if is_gif(bytes) {
        (Format::Gif, GIF_MAX_BYTES)
    } else {
        return Err(PictureError::Unsupported);
    };
    if bytes.len() > most {
        return Err(PictureError::TooLarge);
    }
    let (width, height) = match format {
        Format::Png => png(&bytes[PNG_START.len()..])?,
        Format::Jpeg => jpeg(bytes.get(JFIF_BYTES..).unwrap_or_default())?,
        Format::Gif => gif(bytes)?,
    };
    Ok((format, width, height))
}

fn allowed(width: u32, height: u32, most: u32) -> Result<Size, PictureError> {
    if width == 0 || height == 0 {
        Err(PictureError::Corrupt)
    } else if width.max(height) > MAX_SIDE || width * height > most {
        Err(PictureError::TooLarge)
    } else {
        Ok((width as u16, height as u16))
    }
}

fn png(bytes: &[u8]) -> Result<Size, PictureError> {
    let Some((header, mut chunks)) = bytes.split_first_chunk::<17>() else {
        return Err(PictureError::Corrupt);
    };
    let [w0, w1, w2, w3, h0, h1, h2, h3, 8, 2 | 6, 0, 0, 0, ..] = *header else {
        return Err(PictureError::Unsupported);
    };
    let side = |bytes| u32::from_be_bytes(bytes);
    let size = allowed(
        side([w0, w1, w2, w3]),
        side([h0, h1, h2, h3]),
        STILL_MAX_PIXELS,
    )?;
    loop {
        let Some(([l0, l1, l2, l3, kind @ ..], rest)) = chunks.split_first_chunk::<8>() else {
            return Err(PictureError::Corrupt);
        };
        let length = u32::from_be_bytes([*l0, *l1, *l2, *l3]) as usize;
        match (kind, length, rest.len()) {
            (b"IEND", 0, 4) => return Ok(size),
            (b"IDAT", ..) => {
                let next = length.checked_add(4).and_then(|end| rest.get(end..));
                chunks = next.ok_or(PictureError::Corrupt)?;
            }
            _ => return Err(PictureError::Unsupported),
        }
    }
}

fn jpeg(bytes: &[u8]) -> Result<Size, PictureError> {
    let (mut size, mut rest) = (None, bytes);
    let scan = loop {
        let [0xff, marker, high, low, tail @ ..] = rest else {
            return Err(PictureError::Corrupt);
        };
        let length = usize::from(u16::from_be_bytes([*high, *low]));
        let segment = length
            .checked_sub(2)
            .and_then(|length| tail.split_at_checked(length));
        let (body, next) = segment.ok_or(PictureError::Corrupt)?;
        if bytes.len() - next.len() > JPEG_HEAD_MAX_BYTES {
            return Err(PictureError::Unsupported);
        }
        match (marker, body) {
            (0xdb, [0..=3, values @ ..]) if values.len() == 64 => {}
            (0xc4, [0x00 | 0x01 | 0x10 | 0x11, codes @ ..]) if is_table(codes) => {}
            (0xc0, [8, h1, h0, w1, w0, 3, _, 0x11, _, _, 0x11, _, _, 0x11, _]) => {
                let side = |high, low| u32::from(u16::from_be_bytes([high, low]));
                let known =
                    size.replace(allowed(side(*w1, *w0), side(*h1, *h0), STILL_MAX_PIXELS)?);
                if known.is_some() {
                    return Err(PictureError::Unsupported);
                }
            }
            (0xda, [3, _, _, _, _, _, _, 0, 63, 0]) => break next,
            _ => return Err(PictureError::Unsupported),
        }
        rest = next;
    };
    let whole = scan.strip_suffix(&[0xff, 0xd9]).is_some_and(|scan| {
        let marker = scan.windows(2).any(|pair| pair[0] == 0xff && pair[1] != 0);
        !marker && scan.last() != Some(&0xff)
    });
    size.filter(|_| whole).ok_or(PictureError::Corrupt)
}

fn is_table(codes: &[u8]) -> bool {
    codes
        .split_first_chunk::<16>()
        .is_some_and(|(counts, values)| {
            counts
                .iter()
                .map(|&count| usize::from(count))
                .sum::<usize>()
                == values.len()
        })
}

fn gif(bytes: &[u8]) -> Result<Size, PictureError> {
    let film = Film::open(bytes)?;
    let size = allowed(film.width.into(), film.height.into(), GIF_MAX_PIXELS)?;
    film.check(bytes)?;
    Ok(size)
}
