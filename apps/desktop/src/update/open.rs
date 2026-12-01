pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("only https links are opened".to_owned());
    }
    open(url)
}

pub fn open_folder(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("could not open the folder: {err}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("could not open the folder: {err}"))
    }
}

pub(crate) fn open(url: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let portal = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| err.to_string())
            .and_then(|runtime| {
                runtime.block_on(async {
                    let uri = ashpd::Uri::parse(url).map_err(|err| err.to_string())?;
                    ashpd::desktop::open_uri::OpenFileRequest::default()
                        .send_uri(&uri)
                        .await
                        .map(|_| ())
                        .map_err(|err| err.to_string())
                })
            });
        match portal {
            Ok(()) => Ok(()),
            Err(err) => {
                tracing::debug!(error = %err, "OpenURI did not answer; trying xdg-open");
                std::process::Command::new("xdg-open")
                    .arg(url)
                    .spawn()
                    .map(|_| ())
                    .map_err(|err| format!("could not open the browser: {err}"))
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("could not open the browser: {err}"))
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err(format!("open {url} in the browser"))
    }
}
