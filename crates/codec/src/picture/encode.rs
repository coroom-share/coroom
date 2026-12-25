use std::io::{self, ErrorKind, Write};

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use png::{BitDepth, ColorType, DeflateCompression, EncodingError, Filter};

use super::limits::STILL_MAX_BYTES;
use super::raster::Raster;
use super::scale::SHARP;
use super::{Format, Picture, PictureError, preview};

const QUALITY: u8 = 88;

const LOWER_QUALITIES: [u8; 3] = [80, 70, 60];

pub(super) type Method = (Filter, u8);

pub(super) const PLAIN: Method = (Filter::NoFilter, 6);

pub(super) const FILTERED: Method = (Filter::Adaptive, 4);

const CHUNK: usize = 64 * 1024;

type Still<'a> = (Format, Raster<'a>, Vec<u8>);

pub(super) fn still(raster: Raster<'_>) -> Result<Picture, PictureError> {
    let preview = preview::of(&raster);
    let (format, raster, bytes) = if raster.alpha {
        lossless(raster)?
    } else {
        smallest(raster)?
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

fn smallest(raster: Raster<'_>) -> Result<Still<'_>, PictureError> {
    let lossy = jpeg(&raster, QUALITY)?;
    let most = (lossy.len() + lossy.len() / 4).min(STILL_MAX_BYTES);
    match png(&raster, PLAIN, most) {
        Ok(bytes) => Ok((Format::Png, raster, bytes)),
        Err(_) if lossy.len() <= STILL_MAX_BYTES => Ok((Format::Jpeg, raster, lossy)),
        Err(_) => lower(raster),
    }
}

fn lower(mut raster: Raster<'_>) -> Result<Still<'_>, PictureError> {
    loop {
        let mut size = 0;
        for quality in LOWER_QUALITIES {
            let bytes = jpeg(&raster, quality)?;
            if bytes.len() <= STILL_MAX_BYTES {
                return Ok((Format::Jpeg, raster, bytes));
            }
            size = bytes.len();
        }
        raster = shrunk(raster, STILL_MAX_BYTES as f64 / size as f64);
    }
}

fn lossless(mut raster: Raster<'_>) -> Result<Still<'_>, PictureError> {
    loop {
        let mut most: f64 = 0.0;
        for method in [PLAIN, FILTERED] {
            match png(&raster, method, STILL_MAX_BYTES) {
                Ok(bytes) => return Ok((Format::Png, raster, bytes)),
                Err(Refused::Full(share)) => most = most.max(share),
                Err(Refused::Broken) => return Err(PictureError::Encode),
            }
        }
        raster = shrunk(raster, most);
    }
}

fn shrunk(raster: Raster<'_>, share: f64) -> Raster<'_> {
    let scale = (share.sqrt() * 0.95).min(0.9);
    let side = f64::from(raster.width.max(raster.height)) * scale;
    raster.within(u32::MAX, side as u32, SHARP)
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

struct Sink {
    bytes: Vec<u8>,
    most: usize,
    full: bool,
}

impl Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.bytes.len() + data.len() > self.most {
            self.full = true;
            return Err(ErrorKind::FileTooLarge.into());
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn png(raster: &Raster<'_>, method: Method, most: usize) -> Result<Vec<u8>, Refused> {
    let mut sink = Sink {
        bytes: Vec::new(),
        most,
        full: false,
    };
    let mut rows = 0;
    let written = write_png(raster, method, &mut sink, &mut rows);
    if sink.full {
        Err(Refused::Full(f64::from(rows) / f64::from(raster.height)))
    } else {
        written.map(|()| sink.bytes).map_err(|_| Refused::Broken)
    }
}

fn write_png(
    raster: &Raster<'_>,
    (filter, level): Method,
    sink: &mut Sink,
    rows: &mut u32,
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
        *rows += 1;
    }
    stream.finish()?;
    writer.finish()
}
