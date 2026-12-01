use std::fmt;

use crate::Release;

#[cfg(unix)]
#[derive(Debug)]
pub struct DmaBufPlane {
    pub fd: std::os::fd::OwnedFd,
    pub offset: u32,
    pub stride: u32,
}

#[cfg(unix)]
pub struct DmaBufFrame {
    pub planes: Vec<DmaBufPlane>,
    pub modifier: u64,
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub release: Option<Release>,
}

#[cfg(unix)]
impl fmt::Debug for DmaBufFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DmaBufFrame")
            .field("planes", &self.planes)
            .field("modifier", &format_args!("{:#018x}", self.modifier))
            .field("fourcc", &format_args!("{:#010x}", self.fourcc))
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

#[cfg(unix)]
impl PartialEq for DmaBufFrame {
    fn eq(&self, other: &Self) -> bool {
        use std::os::fd::AsRawFd;
        let planes = |frame: &Self| -> Vec<(i32, u32, u32)> {
            frame
                .planes
                .iter()
                .map(|p| (p.fd.as_raw_fd(), p.offset, p.stride))
                .collect()
        };
        planes(self) == planes(other)
            && (self.modifier, self.fourcc, self.width, self.height)
                == (other.modifier, other.fourcc, other.width, other.height)
    }
}

#[cfg(unix)]
impl Eq for DmaBufFrame {}

#[cfg(windows)]
pub struct D3D11Frame {
    pub texture: windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    pub subresource: u32,
    pub device: windows::Win32::Graphics::Direct3D11::ID3D11Device,
    pub release: Option<Release>,
}

#[cfg(windows)]
impl fmt::Debug for D3D11Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("D3D11Frame")
            .field("subresource", &self.subresource)
            .finish_non_exhaustive()
    }
}

#[cfg(windows)]
impl PartialEq for D3D11Frame {
    fn eq(&self, other: &Self) -> bool {
        use windows::core::Interface;
        self.texture.as_raw() == other.texture.as_raw() && self.subresource == other.subresource
    }
}

#[cfg(windows)]
impl Eq for D3D11Frame {}
