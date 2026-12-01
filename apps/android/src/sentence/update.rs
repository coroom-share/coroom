use coroom_session::update::UpdateError;

use super::Sentence;

pub fn update_text(err: &UpdateError) -> Sentence {
    match err {
        UpdateError::Network(_) => Sentence::new("error_update_network"),
        UpdateError::Damaged(_) => Sentence::new("error_update_damaged"),
        UpdateError::Disk(_) => Sentence::new("error_update_disk"),
        UpdateError::Install(_) => Sentence::logged("error_update_install"),
        UpdateError::Other(_) => Sentence::logged("error_unknown"),
    }
}
