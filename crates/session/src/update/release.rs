use serde::Deserialize;

use super::{DOWNLOADS, RELEASES_PAGE, Version};

pub const FORMAT: u32 = 1;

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
struct Latest {
    format: u32,
    version: String,
    url: String,
    assets: Vec<LatestAsset>,
}

#[derive(Debug, Deserialize)]
struct LatestAsset {
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

pub fn parse_sha256(hex: &str) -> Option<[u8; 32]> {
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
    let latest: Latest =
        serde_json::from_slice(body).map_err(|err| format!("invalid latest.json: {err}"))?;
    if latest.format != FORMAT {
        return Err(format!(
            "latest.json has format {}, this version reads {FORMAT}",
            latest.format
        ));
    }
    let version = Version::parse(&latest.version).ok_or_else(|| {
        format!(
            "latest.json names a version that is not one: {}",
            latest.version
        )
    })?;
    if version <= current {
        return Ok(None);
    }
    let url = Some(latest.url)
        .filter(|url| url.starts_with(RELEASES_PAGE))
        .unwrap_or_else(|| RELEASES_PAGE.to_owned());
    let assets = latest
        .assets
        .into_iter()
        .filter(|asset| asset.url.starts_with(DOWNLOADS))
        .map(|asset| {
            let sha256 = parse_sha256(&asset.sha256)
                .ok_or_else(|| format!("latest.json has an invalid SHA-256 for {}", asset.name))?;
            Ok(Asset {
                name: asset.name,
                url: asset.url,
                size: asset.size,
                sha256: Some(sha256),
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(Some(Release {
        version: version.to_string(),
        url,
        assets,
    }))
}
