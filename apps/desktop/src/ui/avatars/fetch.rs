use super::*;

pub fn disk_cache() -> DiskCache {
    DiskCache::in_data_dir(&crate::ui::settings::data_dir())
}

pub fn image_of(png: &[u8]) -> Option<AvatarImage> {
    let image = avatar::decode(png)?;
    AvatarImage::from_rgba_levels(
        avatar::levels(&image)
            .into_iter()
            .map(|level| (level.width(), level.into_raw()))
            .collect(),
    )
}

pub fn fetch(
    session: Option<Session>,
    cache: &DiskCache,
    wanted: Vec<(u64, u64)>,
    notify: &Notify,
) {
    let loaded = |version: u64, png: Result<&[u8], Unavailable>| {
        notify(Message::Event(Event::AvatarLoaded {
            version,
            image: png.and_then(|png| image_of(png).ok_or(Unavailable::Unusable)),
        }));
    };
    let mut remote = Vec::new();
    for (user, version) in wanted {
        match cache.load(version) {
            Some(png) => loaded(version, Ok(&png)),
            None => remote.push((user, version)),
        }
    }
    if remote.is_empty() {
        return;
    }
    let Some(session) = session else {
        for (_, version) in remote {
            loaded(version, Err(Unavailable::Unreachable));
        }
        return;
    };
    let versions: HashMap<u64, u64> = remote.iter().copied().collect();
    let users: Vec<u64> = remote.iter().map(|(user, _)| *user).collect();
    let mut answered = HashSet::new();
    let result = account::download_avatars(&session, &users, |user, result| {
        let Some(&version) = versions.get(&user) else {
            return;
        };
        answered.insert(version);
        match result {
            Ok(Some(png)) if avatar::matches_version(&png, version) => {
                if let Err(err) = cache.store(version, &png) {
                    tracing::debug!(error = %err, "could not save the avatar in the cache");
                }
                loaded(version, Ok(&png));
            }
            Ok(_) => loaded(version, Err(Unavailable::Unusable)),
            Err(err) => {
                tracing::debug!(user, error = %err, "could not download the avatar");
                loaded(version, Err(Unavailable::Unreachable));
            }
        }
    });
    if let Err(err) = result {
        tracing::debug!(error = %err, "could not request the avatars");
    }
    for (_, version) in remote {
        if !answered.contains(&version) {
            loaded(version, Err(Unavailable::Unreachable));
        }
    }
}

pub fn upload(session: &Session, cache: &DiskCache, path: &std::path::Path, notify: &Notify) {
    let result = avatar::prepare_file(path)
        .map_err(|err| err.message().to_owned())
        .and_then(|png| account::upload_avatar(session, png));
    if let Ok(Some(version)) = &result {
        fetch(
            Some(session.clone()),
            cache,
            vec![(session.credentials.user_id, *version)],
            notify,
        );
    }
    notify(Message::Event(Event::AvatarChanged(result)));
}

pub fn pick_image() -> Result<Option<PathBuf>, String> {
    #[cfg(target_os = "linux")]
    {
        pick_linux()
    }
    #[cfg(target_os = "windows")]
    {
        pick_windows()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(t!("avatar-without-picker").to_owned())
    }
}

pub(crate) const PATTERNS: [&str; 4] = ["*.png", "*.jpg", "*.jpeg", "*.webp"];

#[cfg(target_os = "linux")]
pub(crate) fn pick_linux() -> Result<Option<PathBuf>, String> {
    use ashpd::desktop::ResponseError;
    use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())?;
    let mut filter = FileFilter::new(t!("avatar-filter-pictures")).mimetype("image/png");
    filter = filter.mimetype("image/jpeg").mimetype("image/webp");
    for pattern in PATTERNS {
        filter = filter.glob(pattern);
    }
    let picked = runtime.block_on(async {
        SelectedFiles::open_file()
            .title(t!("avatar-choose-title"))
            .accept_label(t!("avatar-choose-button"))
            .modal(true)
            .filter(filter)
            .send()
            .await?
            .response()
    });
    match picked {
        Ok(files) => Ok(files
            .uris()
            .first()
            .and_then(|uri| crate::ui::sound::file_uri_to_path(uri.as_str()))),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub(crate) fn pick_windows() -> Result<Option<PathBuf>, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HRESULT, PCWSTR};

    let wide = |text: &str| -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    if init.is_err() {
        return Err(init.message());
    }
    let title = wide(t!("avatar-choose-title"));
    let label = wide(t!("avatar-filter-pictures"));
    let spec = wide(&PATTERNS.join(";"));
    let filters = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(label.as_ptr()),
        pszSpec: PCWSTR(spec.as_ptr()),
    }];
    let shown: windows::core::Result<Option<PathBuf>> = unsafe {
        (|| {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetTitle(PCWSTR(title.as_ptr()))?;
            dialog.SetFileTypes(&filters)?;
            let options = dialog.GetOptions()?;
            dialog.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
            if let Err(err) = dialog.Show(None) {
                if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    return Ok(None);
                }
                return Err(err);
            }
            let item = dialog.GetResult()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = PathBuf::from(OsString::from_wide(name.as_wide()));
            CoTaskMemFree(Some(name.as_ptr().cast()));
            Ok(Some(path))
        })()
    };
    unsafe { CoUninitialize() };
    shown.map_err(|err| err.message())
}
