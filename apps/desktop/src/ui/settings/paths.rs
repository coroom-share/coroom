use super::*;

pub(super) fn temporary_path(path: &Path) -> PathBuf {
    path.with_extension(format!("toml.{}.tmp", std::process::id()))
}

pub fn data_dir() -> PathBuf {
    crate::remote::default_data_dir()
}

pub fn explicit_data_dir() -> Option<PathBuf> {
    std::env::var_os("COROOM_DATA_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

pub fn path_in(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}
