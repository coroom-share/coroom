use super::*;

pub fn pick_checked() -> Result<Option<PathBuf>, String> {
    checked(pick_tone())
}

pub fn checked(picked: Result<Option<PathBuf>, String>) -> Result<Option<PathBuf>, String> {
    let picked = picked.map_err(|error| {
        tracing::warn!(%error, "could not open the file chooser");
        t!(
            "settings-tone-could-not-choose",
            path = crate::logging::log_path().display().to_string()
        )
    })?;
    if let Some(file) = &picked {
        check_tone(file)?;
    }
    Ok(picked)
}

pub fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let path = match rest.find('/') {
        Some(0) => rest,
        Some(slash) if &rest[..slash] == "localhost" => &rest[slash..],
        _ => return None,
    };
    let mut bytes = Vec::with_capacity(path.len());
    let mut chars = path.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let hex = [chars.next()?, chars.next()?];
            let hex = std::str::from_utf8(&hex).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }
    #[cfg(not(unix))]
    {
        Some(PathBuf::from(String::from_utf8(bytes).ok()?))
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn pick_tone() -> Result<Option<PathBuf>, String> {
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
        Err(t!("settings-tone-without-picker").to_owned())
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn pick_linux() -> Result<Option<PathBuf>, String> {
    use ashpd::desktop::ResponseError;
    use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())?;
    let mut filter = FileFilter::new(t!("settings-tone-filter-sounds"));
    for pattern in ["*.wav", "*.ogg", "*.oga", "*.opus", "*.flac", "*.mp3"] {
        filter = filter.glob(pattern);
    }
    let picked = runtime.block_on(async {
        SelectedFiles::open_file()
            .title(t!("settings-choose-tone"))
            .accept_label(t!("settings-tone-choose"))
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
            .and_then(|uri| file_uri_to_path(uri.as_str()))),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub(crate) fn pick_windows() -> Result<Option<PathBuf>, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HRESULT, PCWSTR, w};

    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    if init.is_err() {
        return Err(init.message());
    }
    let title = wide(t!("settings-choose-tone").as_ref());
    let label = wide(t!("settings-tone-filter-wav").as_ref());
    let filters = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(label.as_ptr()),
        pszSpec: w!("*.wav"),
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
