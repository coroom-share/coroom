use std::path::PathBuf;
use std::sync::Arc;

use super::{Offered, contents};

mod clipboard;
mod dialog;
#[cfg(test)]
mod tests;

pub(super) async fn paste() -> Vec<Offered> {
    match clipboard::Clipboard::open() {
        Ok(clipboard) => contents::offered(clipboard),
        Err(err) => {
            tracing::warn!(error = %err, "could not open the clipboard");
            Vec::new()
        }
    }
}

pub(super) async fn pick() -> Vec<Offered> {
    let patterns = contents::PICTURES.map(|extension| format!("*.{extension}"));
    match dialog::open(t!("clip-filter-pictures"), &patterns.join(";")) {
        Ok(files) => files.into_iter().map(Offered::File).collect(),
        Err(err) => {
            tracing::warn!(error = %err, "could not open the file chooser");
            Vec::new()
        }
    }
}

pub(super) async fn save(name: String, bytes: Arc<Vec<u8>>) -> Result<Option<PathBuf>, String> {
    let Some(path) = dialog::save(&name)? else {
        return Ok(None);
    };
    std::fs::write(&path, bytes.as_slice()).map_err(|err| err.to_string())?;
    Ok(Some(path))
}
