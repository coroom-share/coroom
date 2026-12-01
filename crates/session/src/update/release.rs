use serde::Deserialize;

use super::{DOWNLOADS, RELEASES_PAGE, Version};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Package {
    WindowsZip,
    AndroidApk,
}

impl Package {
    pub fn asset_name(self, version: &str) -> String {
        match self {
            Package::WindowsZip => format!("coroom-{version}-windows-x64.zip"),
            Package::AndroidApk => format!("coroom-{version}-android.apk"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<[u8; 32]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn new(version: &str) -> Self {
        Self {
            version: version.to_owned(),
            url: format!("{RELEASES_PAGE}/tag/v{version}"),
            assets: Vec::new(),
        }
    }

    pub fn asset(&self, package: Package) -> Option<&Asset> {
        let name = package.asset_name(&self.version);
        self.assets.iter().find(|asset| asset.name == name)
    }
}

#[derive(Debug, Deserialize)]
struct LatestRelease {
    tag_name: String,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

pub fn parse_digest(digest: &str) -> Option<[u8; 32]> {
    let hex = digest.trim().strip_prefix("sha256:")?;
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (byte, pair) in out.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let text = std::str::from_utf8(pair).ok()?;
        *byte = u8::from_str_radix(text, 16).ok()?;
    }
    Some(out)
}

pub fn newer_than(current: &str, body: &[u8]) -> Result<Option<Release>, String> {
    let current =
        Version::parse(current).ok_or_else(|| format!("invalid own version: {current}"))?;
    let release: LatestRelease =
        serde_json::from_slice(body).map_err(|err| format!("invalid GitHub response: {err}"))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let Some(latest) = Version::parse(&release.tag_name) else {
        return Err(format!(
            "the latest release has a tag that is not a version: {}",
            release.tag_name
        ));
    };
    if latest <= current {
        return Ok(None);
    }
    let url = release
        .html_url
        .filter(|url| url.starts_with("https://github.com/"))
        .unwrap_or_else(|| RELEASES_PAGE.to_owned());
    let assets = release
        .assets
        .into_iter()
        .filter(|asset| asset.browser_download_url.starts_with(DOWNLOADS))
        .map(|asset| Asset {
            sha256: asset.digest.as_deref().and_then(parse_digest),
            name: asset.name,
            url: asset.browser_download_url,
            size: asset.size,
        })
        .collect();
    Ok(Some(Release {
        version: latest.to_string(),
        url,
        assets,
    }))
}
