use std::io::Write;

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use png::{BitDepth, ColorType, DeflateCompression, EncodingError, Filter};

use super::limits::STILL_MAX_BYTES;
use super::raster::{Raster, fit};
use super::scale::{SHARP, resize};
use super::sink::{Sink, WhenFull};
use super::{Format, Picture, PictureError, preview};

const QUALITY: u8 = 88;

const LOWER_QUALITIES: [u8; 3] = [80, 70, 60];

pub(super) type Method = (Filter, u8);

pub(super) const PLAIN: Method = (Filter::NoFilter, 6);

pub(super) const FILTERED: Method = (Filter::Adaptive, 5);

const CHUNK: usize = 64 * 1024;

const FEW_CLEAR_PIXELS: f64 = 0.2;

type Still<'a> = (Format, Raster<'a>, Vec<u8>);

pub(super) fn still(raster: Raster<'_>) -> Result<Picture, PictureError> {
    let preview = preview::of(&raster);
    let (format, raster, bytes) = if raster.alpha {
        transparent(raster)?
    } else {
        opaque(raster)?
    };
    let side = |length: u32| u16::try_from(length).map_err(|_| PictureError::Encode);
    Ok(Picture {
        format,
        width: side(raster.width)?,
        height: side(raster.height)?,
        bytes,
        preview,
    })
}

fn transparent(raster: Raster<'_>) -> Result<Still<'_>, PictureError> {
    if raster.clear_share() > FEW_CLEAR_PIXELS {
        let attempt = |raster: &Raster<'_>| lossless(raster, STILL_MAX_BYTES, WhenFull::Count);
        let (raster, bytes) = fitted(raster, attempt)?;
        return Ok((Format::Png, raster, bytes));
    }
    match lossless(&raster, STILL_MAX_BYTES, WhenFull::Stop) {
        Ok(bytes) => Ok((Format::Png, raster, bytes)),
        Err(_) => opaque(raster.flattened()),
    }
}

fn opaque(raster: Raster<'_>) -> Result<Still<'_>, PictureError> {
    let lossy = jpeg(&raster, QUALITY)?;
    let most = (lossy.len() + lossy.len() / 4).min(STILL_MAX_BYTES);
    if let Ok(bytes) = lossless(&raster, most, WhenFull::Stop) {
        return Ok((Format::Png, raster, bytes));
    }
    if lossy.len() <= STILL_MAX_BYTES {
        return Ok((Format::Jpeg, raster, lossy));
    }
    let (raster, bytes) = fitted(raster, |raster| {
        let mut share = 1.0;
        for quality in LOWER_QUALITIES {
            let bytes = jpeg(raster, quality).map_err(|_| Refused::Broken)?;
            if bytes.len() <= STILL_MAX_BYTES {
                return Ok(bytes);
            }
            share = STILL_MAX_BYTES as f64 / bytes.len() as f64;
        }
        Err(Refused::Full(share))
    })?;
    Ok((Format::Jpeg, raster, bytes))
}

fn fitted<'a>(
    raster: Raster<'a>,
    attempt: impl Fn(&Raster<'_>) -> Result<Vec<u8>, Refused>,
) -> Result<(Raster<'a>, Vec<u8>), PictureError> {
    let mut smaller = None;
    let mut side = f64::from(raster.width.max(raster.height));
    loop {
        match attempt(smaller.as_ref().unwrap_or(&raster)) {
            Ok(bytes) => return Ok((smaller.unwrap_or(raster), bytes)),
            Err(Refused::Full(share)) => {
                side *= (share.sqrt() * 0.95).min(0.9);
                let (width, height) = fit(raster.width, raster.height, u32::MAX, side as u32);
                smaller = Some(resize(&raster, width, height, SHARP));
            }
            Err(Refused::Broken) => return Err(PictureError::Encode),
        }
    }
}

fn lossless(raster: &Raster<'_>, most: usize, full: WhenFull) -> Result<Vec<u8>, Refused> {
    match png(raster, PLAIN, most, full) {
        Ok(plain) => {
            let filtered = png(raster, FILTERED, plain.len() - 1, WhenFull::Stop);
            Ok(filtered.unwrap_or(plain))
        }
        Err(Refused::Full(plain)) => match png(raster, FILTERED, most, full) {
            Err(Refused::Full(filtered)) => Err(Refused::Full(plain.max(filtered))),
            other => other,
        },
        broken => broken,
    }
}

fn jpeg(raster: &Raster<'_>, quality: u8) -> Result<Vec<u8>, PictureError> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .write_image(
            &raster.data,
            raster.width,
            raster.height,
            ExtendedColorType::Rgb8,
        )
        .map_err(|_| PictureError::Encode)?;
    Ok(bytes)
}

pub(super) enum Refused {
    Full(f64),
    Broken,
}

pub(super) fn png(
    raster: &Raster<'_>,
    method: Method,
    most: usize,
    full: WhenFull,
) -> Result<Vec<u8>, Refused> {
    let mut sink = Sink::new(most, full);
    let written = write_png(raster, method, &mut sink);
    if sink.is_full() {
        return Err(Refused::Full(most as f64 / sink.offered as f64));
    }
    written.map(|()| sink.bytes).map_err(|_| Refused::Broken)
}

fn write_png(
    raster: &Raster<'_>,
    (filter, level): Method,
    sink: &mut Sink,
) -> Result<(), EncodingError> {
    let mut encoder = png::Encoder::new(sink, raster.width, raster.height);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_color(if raster.alpha {
        ColorType::Rgba
    } else {
        ColorType::Rgb
    });
    encoder.set_deflate_compression(DeflateCompression::Level(level));
    encoder.set_filter(filter);
    let mut writer = encoder.write_header()?;
    let mut stream = writer.stream_writer_with_size(CHUNK)?;
    for row in raster
        .data
        .chunks_exact(raster.width as usize * raster.channels())
    {
        stream.write_all(row)?;
    }
    stream.finish()?;
    writer.finish()
}
