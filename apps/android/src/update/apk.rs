use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    Missing,
    Failed(shared::UpdateError),
}

pub fn download_apk(
    release: &Release,
    dir: &Path,
    control: &DownloadControl,
    progress: &mut dyn FnMut(Progress),
) -> Result<Downloaded, DownloadError> {
    let Some(asset) = release.asset(Package::AndroidApk) else {
        return Err(DownloadError::Missing);
    };
    shared::download(
        asset,
        dir,
        &shared::user_agent(CURRENT),
        control,
        &mut |done, total| progress(Progress::bytes(done, total)),
    )
    .map_err(DownloadError::Failed)
}

pub(super) fn apk_version(name: &str) -> Option<shared::Version> {
    let (version, rest) = name.strip_prefix("coroom-")?.split_once("-android.apk")?;
    (rest.is_empty() || rest.ends_with(".part")).then_some(())?;
    shared::Version::parse(version)
}

pub fn newest_apk(dir: &Path) -> Option<shared::Version> {
    let current = shared::Version::parse(CURRENT)?;
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().to_string_lossy().into_owned();
            if name.ends_with(".part") {
                return None;
            }
            apk_version(&name)
        })
        .filter(|version| *version > current)
        .max()
}

pub(super) fn remove_installed(dir: &Path) {
    let Some(current) = shared::Version::parse(CURRENT) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if apk_version(&name).is_some_and(|version| version <= current) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
