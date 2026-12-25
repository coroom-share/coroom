use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use ashpd::desktop::ResponseError;
use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
use ashpd::documents::file_transfer::FileTransfer;

use super::kinds;
use crate::clip::Offered;
use crate::ui::sound::file_uri_to_path;

pub fn files(sent: &[u8], until: Instant) -> Vec<PathBuf> {
    let Some(key) = kinds::key(sent) else {
        return Vec::new();
    };
    let retrieve = async {
        tokio::time::timeout_at(until.into(), async {
            let transfer = FileTransfer::new().await?;
            transfer.retrieve_files(&key, Default::default()).await
        })
        .await
        .map_err(|_| "no answer from the portal".to_owned())?
        .map_err(|err| err.to_string())
    };
    let files = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())
        .and_then(|runtime| runtime.block_on(retrieve));
    match files {
        Ok(files) => files.into_iter().map(PathBuf::from).collect(),
        Err(err) => {
            tracing::warn!(error = %err, "the portal did not hand over the files");
            Vec::new()
        }
    }
}

pub async fn pick() -> Vec<Offered> {
    let images = FileFilter::new(t!("clip-filter-pictures"));
    let filter = kinds::ADMITTED.iter().fold(images, |filter, format| {
        filter.mimetype(format.to_mime_type())
    });
    let picked = SelectedFiles::open_file()
        .title(t!("clip-pick-title"))
        .accept_label(t!("avatar-choose-button"))
        .modal(true)
        .multiple(true)
        .filter(filter)
        .send()
        .await
        .and_then(|request| request.response());
    let paths = chosen(picked).unwrap_or_else(|err| {
        tracing::warn!(error = %err, "no images from the file dialog");
        Vec::new()
    });
    paths.into_iter().map(Offered::File).collect()
}

pub async fn save(name: String, bytes: Arc<Vec<u8>>) -> Result<Option<PathBuf>, String> {
    let kind = Path::new(&name).extension().and_then(|kind| kind.to_str());
    let filter = kind.map(|kind| FileFilter::new(&kind.to_uppercase()).glob(&format!("*.{kind}")));
    let picked = SelectedFiles::save_file()
        .title(t!("clip-save-title"))
        .accept_label(t!("clip-save-button"))
        .modal(true)
        .current_name(name.as_str())
        .filters(filter)
        .send()
        .await
        .and_then(|request| request.response());
    let Some(path) = chosen(picked)?.into_iter().next() else {
        return Ok(None);
    };
    let target = path.clone();
    let written = super::elsewhere(move || write(&target, &bytes)).await;
    written
        .ok_or("no thread to save on")?
        .map_err(|err| err.to_string())?;
    Ok(Some(path))
}

pub fn chosen(picked: Result<SelectedFiles, ashpd::Error>) -> Result<Vec<PathBuf>, String> {
    let files = match picked {
        Err(ashpd::Error::Response(ResponseError::Cancelled | ResponseError::Other)) => {
            return Ok(Vec::new());
        }
        picked => picked.map_err(|err| err.to_string())?,
    };
    let paths: Vec<_> = files
        .uris()
        .iter()
        .filter_map(|uri| file_uri_to_path(uri.as_str()))
        .collect();
    if paths.is_empty() {
        return Err("the dialog named no local file".to_owned());
    }
    Ok(paths)
}

pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let moment = SystemTime::now().duration_since(UNIX_EPOCH);
    let moment = moment.unwrap_or_default().as_nanos();
    let draft = path.with_file_name(format!(".coroom-{moment:x}"));
    let mut file = match File::create_new(&draft) {
        Err(err) if err.kind() == ErrorKind::PermissionDenied => return fs::write(path, bytes),
        made => made?,
    };
    if let Ok(old) = fs::metadata(path) {
        let _ = file.set_permissions(old.permissions());
    }
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&draft, path));
    if written.is_err() {
        let _ = fs::remove_file(&draft);
    }
    written
}
