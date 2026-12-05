use super::*;

pub(crate) fn failure_note() -> PathBuf {
    downloads_dir().join("fallo.txt")
}

pub(crate) fn blocked_note() -> PathBuf {
    downloads_dir().join("do-not-install.txt")
}

pub fn take_install_failure() -> Option<String> {
    let path = failure_note();
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

pub(crate) fn note_install_failure(err: &str) {
    let path = failure_note();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, err);
}

pub fn blocked_install() -> Option<(String, String)> {
    let path = blocked_note();
    let text = std::fs::read_to_string(&path).ok()?;
    let (version, reason) = text.split_once('\n').unwrap_or((text.as_str(), ""));
    let newer = coroom_session::update::Version::parse(version)
        .zip(coroom_session::update::Version::parse(CURRENT))
        .is_some_and(|(blocked, current)| blocked > current);
    if !newer {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some((version.trim().to_owned(), reason.trim().to_owned()))
}

pub(crate) fn block_install(version: &str, err: &str) {
    note_install_failure(err);
    let _ = std::fs::write(blocked_note(), format!("{version}\n{err}"));
}

pub fn left_unfinished() -> bool {
    let staged = exe_dir().and_then(|dir| zip::staged_version(&dir));
    unfinished(
        staged.as_deref(),
        blocked_note().exists(),
        failure_note().exists(),
    )
}

pub(crate) fn unfinished(staged: Option<&str>, blocked: bool, failed: bool) -> bool {
    let current = coroom_session::update::Version::parse(CURRENT);
    let staged_newer = staged
        .and_then(coroom_session::update::Version::parse)
        .zip(current)
        .is_some_and(|(staged, current)| staged > current);
    staged_newer || blocked || failed
}
