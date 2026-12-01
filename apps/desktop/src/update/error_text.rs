use super::UpdateError;

pub fn update_text(err: &UpdateError) -> String {
    match err {
        UpdateError::Network(_) => t!("error-update-network").to_owned(),
        UpdateError::Damaged(_) => t!("error-update-damaged").to_owned(),
        UpdateError::Disk(_) => t!("error-update-disk").to_owned(),
        UpdateError::Install(_) => install_text(),
        UpdateError::Other(_) => t!("error-unknown", path = log_path()),
    }
}

pub fn install_text() -> String {
    t!("error-update-install", path = log_path())
}

fn log_path() -> String {
    crate::logging::log_path().display().to_string()
}
