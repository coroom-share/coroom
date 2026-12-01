use super::UpdateError;

pub fn update_text(err: &UpdateError) -> String {
    match err {
        UpdateError::Network(_) => t!("error-update-network").to_owned(),
        UpdateError::Damaged(_) => t!("error-update-damaged").to_owned(),
        UpdateError::Disk(_) => t!("error-update-disk").to_owned(),
        UpdateError::Install(_) => install_text(),
        UpdateError::Other(_) => t!("error-unknown").to_owned(),
    }
}

pub fn install_text() -> String {
    t!("error-update-install").to_owned()
}
