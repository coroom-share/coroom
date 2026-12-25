use std::fmt;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use coroom_session::codec::picture::{
    Picture, PictureError, SOURCE_MAX_BYTES, prepare, prepare_rgba,
};

#[cfg(any(target_os = "windows", test))]
mod contents;
pub mod drops;
pub mod window;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as platform;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod platform {
    use std::path::PathBuf;
    use std::sync::Arc;

    use super::Offered;

    pub(super) async fn paste() -> Vec<Offered> {
        Vec::new()
    }

    pub(super) async fn pick() -> Vec<Offered> {
        Vec::new()
    }

    pub(super) async fn save(
        _name: String,
        _bytes: Arc<Vec<u8>>,
    ) -> Result<Option<PathBuf>, String> {
        Ok(None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offered {
    File(PathBuf),
    Encoded(Vec<u8>),
    Rgba {
        width: u32,
        height: u32,
        data: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropEvent {
    Entered,
    Left,
    Dropped(Vec<Offered>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    Unreadable(String),
    Picture(PictureError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Unreadable(reason) => write!(f, "the file cannot be read: {reason}"),
            LoadError::Picture(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for LoadError {}

fn read_file(path: &Path) -> Result<Vec<u8>, LoadError> {
    let shown = path.display();
    let unreadable = |err: std::io::Error| LoadError::Unreadable(format!("{shown}: {err}"));
    if !std::fs::metadata(path).map_err(unreadable)?.is_file() {
        return Err(LoadError::Unreadable(format!("{shown} is not a file")));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(unreadable)?
        .take(SOURCE_MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    Ok(bytes)
}

pub fn read(offered: Offered) -> Result<Offered, LoadError> {
    match offered {
        Offered::File(path) => read_file(&path).map(Offered::Encoded),
        read => Ok(read),
    }
}

pub fn load(offered: Offered) -> Result<Picture, LoadError> {
    match offered {
        Offered::File(path) => prepare(&read_file(&path)?),
        Offered::Encoded(bytes) => prepare(&bytes),
        Offered::Rgba {
            width,
            height,
            data,
        } => prepare_rgba(width, height, &data),
    }
    .map_err(LoadError::Picture)
}

pub async fn paste() -> Vec<Offered> {
    platform::paste().await
}

pub async fn pick() -> Vec<Offered> {
    platform::pick().await
}

pub async fn save(suggested_name: String, bytes: Arc<Vec<u8>>) -> Result<Option<PathBuf>, String> {
    platform::save(suggested_name, bytes).await
}

#[cfg(test)]
mod tests;
