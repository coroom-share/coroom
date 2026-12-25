use std::path::PathBuf;
use std::sync::Arc;

use super::Offered;

pub(super) async fn paste() -> Vec<Offered> {
    Vec::new()
}

pub(super) async fn pick() -> Vec<Offered> {
    Vec::new()
}

pub(super) async fn save(_name: String, _bytes: Arc<Vec<u8>>) -> Result<Option<PathBuf>, String> {
    Ok(None)
}
