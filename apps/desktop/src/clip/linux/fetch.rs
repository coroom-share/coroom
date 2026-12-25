use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coroom_session::codec::picture::SOURCE_MAX_BYTES;
use image::{ImageFormat, ImageReader, Limits};

use super::device::Shared;
use super::kinds::{ADMITTED, KEYS, LISTS, PICTURES, TEXTS, among, listed};
use super::offer::Offer;
use super::portal;
use crate::clip::Offered;
use crate::portal::in_flatpak;

const NAMES: usize = 1024 * 1024;

pub const PIXELS: usize = SOURCE_MAX_BYTES;

const PASTING: Duration = Duration::from_secs(30);

const DROPPING: Duration = Duration::from_secs(10);

pub fn wanted(kinds: &[String]) -> Option<&str> {
    among(&KEYS, kinds)
        .chain(among(&LISTS, kinds))
        .chain(among(&PICTURES, kinds))
        .next()
}

pub fn pasted(shared: &Shared, offer: &Offer) -> Vec<Offered> {
    let until = Instant::now() + PASTING;
    let kinds = offer.kinds();
    match files(shared, offer, &kinds, until) {
        Some(Named { files, image: true }) => files,
        _ if among(&TEXTS, &kinds).next().is_some() => Vec::new(),
        _ => encoded(shared, offer, &kinds, until),
    }
}

pub fn dropped(shared: &Shared, offer: &Offer) -> Vec<Offered> {
    let until = Instant::now() + DROPPING;
    let kinds = offer.kinds();
    match files(shared, offer, &kinds, until) {
        Some(named) => named.files,
        None => encoded(shared, offer, &kinds, until),
    }
}

struct Named {
    files: Vec<Offered>,
    image: bool,
}

fn files(shared: &Shared, offer: &Offer, kinds: &[String], until: Instant) -> Option<Named> {
    let named = |wanted: &[&str], paths: &dyn Fn(&[u8]) -> Vec<PathBuf>| {
        let kind = among(wanted, kinds).next()?;
        let paths = paths(&offer.read(shared, kind, NAMES, until)?);
        super::within(until, move || checked(paths, until))?
    };
    let keyed = || named(&KEYS, &|key| portal::files(key, until));
    let listed = || named(&LISTS, &listed);
    if in_flatpak() {
        keyed().or_else(listed)
    } else {
        listed().or_else(keyed)
    }
}

fn checked(mut paths: Vec<PathBuf>, until: Instant) -> Option<Named> {
    paths.retain(|path| path.is_file() || path.is_dir() || !path.exists());
    let mut opening = paths.iter().take_while(|_| Instant::now() < until);
    let image = opening.any(|path| is_picture(path));
    paths.iter().any(|path| path.is_file()).then(|| Named {
        files: paths.into_iter().map(Offered::File).collect(),
        image,
    })
}

fn encoded(shared: &Shared, offer: &Offer, kinds: &[String], until: Instant) -> Vec<Offered> {
    let mut cut = None;
    for kind in among(&PICTURES, kinds).take_while(|_| Instant::now() < until) {
        let Some(bytes) = offer.read(shared, kind, PIXELS, until) else {
            continue;
        };
        let whole = bytes.len() <= PIXELS;
        match picture(bytes) {
            Some(found) if whole => return vec![found],
            found => cut = cut.or(found),
        }
    }
    cut.into_iter().collect()
}

fn picture(bytes: Vec<u8>) -> Option<Offered> {
    match image::guess_format(&bytes).ok()? {
        ImageFormat::Bmp if bytes.len() <= PIXELS => bitmap(&bytes),
        format => (format == ImageFormat::Bmp || ADMITTED.contains(&format))
            .then_some(Offered::Encoded(bytes)),
    }
}

fn bitmap(bytes: &[u8]) -> Option<Offered> {
    let mut limits = Limits::default();
    limits.max_alloc = Some(3 * PIXELS as u64);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Bmp);
    reader.limits(limits);
    let decoded = reader.decode();
    let image = decoded
        .inspect_err(|err| tracing::info!(error = %err, "a bitmap could not be read"))
        .ok()?
        .into_rgba8();
    Some(Offered::Rgba {
        width: image.width(),
        height: image.height(),
        data: image.into_raw(),
    })
}

fn is_picture(path: &Path) -> bool {
    let mut head = Vec::new();
    path.is_file()
        && std::fs::File::open(path)
            .and_then(|file| file.take(16).read_to_end(&mut head))
            .is_ok()
        && image::guess_format(&head).is_ok_and(|format| ADMITTED.contains(&format))
}
