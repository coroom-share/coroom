mod release;
mod version;

pub use release::{Asset, FORMAT, Package, Release, newer_than};
pub use version::Version;

pub const RELEASES_PAGE: &str = "https://github.com/coroom-share/coroom/releases";

pub const DOWNLOADS: &str = "https://github.com/coroom-share/coroom/releases/download/";
