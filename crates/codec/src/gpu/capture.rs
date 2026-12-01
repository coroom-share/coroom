#[cfg(any(unix, windows))]
use std::fmt;

#[cfg(any(unix, windows))]
use super::KeepAlive;

#[cfg(unix)]
#[derive(Debug)]
pub struct DmaBufPlane {
    pub fd: std::os::fd::OwnedFd,
    pub offset: u32,
    pub stride: u32,
}

#[cfg(unix)]
pub struct DmaBufImage {
    pub planes: Vec<DmaBufPlane>,
    pub modifier: u64,
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub keepalive: Option<KeepAlive>,
}

#[cfg(unix)]
impl fmt::Debug for DmaBufImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DmaBufImage")
            .field("planes", &self.planes)
            .field("modifier", &format_args!("{:#018x}", self.modifier))
            .field("fourcc", &fourcc_name(self.fourcc))
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

pub fn fourcc_name(code: u32) -> String {
    code.to_le_bytes()
        .iter()
        .map(|&byte| {
            if byte.is_ascii_graphic() {
                char::from(byte)
            } else {
                '?'
            }
        })
        .collect()
}

#[cfg(windows)]
pub struct D3D11Image {
    pub texture: windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    pub subresource: u32,
    pub device: windows::Win32::Graphics::Direct3D11::ID3D11Device,
    pub width: u32,
    pub height: u32,
    pub keepalive: Option<KeepAlive>,
}

#[cfg(windows)]
impl fmt::Debug for D3D11Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("D3D11Image")
            .field("subresource", &self.subresource)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}
