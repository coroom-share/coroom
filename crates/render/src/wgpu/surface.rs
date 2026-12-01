use super::GpuContext;
use crate::hdr::HDR_FORMAT;
use crate::{PresentMode, RenderError};

pub fn choose_present_mode(available: &[::wgpu::PresentMode]) -> PresentMode {
    if available.contains(&::wgpu::PresentMode::Immediate) {
        PresentMode::Immediate
    } else if available.contains(&::wgpu::PresentMode::Mailbox) {
        PresentMode::Mailbox
    } else {
        PresentMode::Fifo
    }
}

fn to_wgpu_mode(mode: PresentMode) -> ::wgpu::PresentMode {
    match mode {
        PresentMode::Immediate => ::wgpu::PresentMode::Immediate,
        PresentMode::Mailbox => ::wgpu::PresentMode::Mailbox,
        PresentMode::Fifo => ::wgpu::PresentMode::Fifo,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HdrSurface {
    pub sdr_white_scale: f32,
    pub headroom: f32,
}

#[derive(Debug, Clone)]
pub struct SurfaceSetup {
    pub config: ::wgpu::SurfaceConfiguration,
    pub render_format: ::wgpu::TextureFormat,
    pub mode: PresentMode,
    pub hdr: Option<HdrSurface>,
}

#[derive(Debug)]
pub enum Acquired {
    Frame(::wgpu::SurfaceTexture),
    Skip,
}

impl GpuContext {
    pub fn surface_setup(
        &self,
        surface: &::wgpu::Surface<'_>,
        width: u32,
        height: u32,
    ) -> Result<SurfaceSetup, RenderError> {
        self.surface_setup_with(surface, width, height, false)
    }

    pub fn hdr_available(&self, surface: &::wgpu::Surface<'_>) -> bool {
        surface
            .get_capabilities(&self.adapter)
            .color_spaces(HDR_FORMAT)
            .contains(::wgpu::SurfaceColorSpaces::EXTENDED_SRGB_LINEAR)
    }

    pub fn surface_setup_with(
        &self,
        surface: &::wgpu::Surface<'_>,
        width: u32,
        height: u32,
        hdr: bool,
    ) -> Result<SurfaceSetup, RenderError> {
        let caps = surface.get_capabilities(&self.adapter);
        let (format, color_space, hdr) = if hdr && self.hdr_available(surface) {
            let info = surface.display_hdr_info(&self.adapter);
            let hdr = HdrSurface {
                sdr_white_scale: crate::hdr::sdr_white_scale(&info),
                headroom: crate::hdr::headroom(&info),
            };
            (
                HDR_FORMAT,
                ::wgpu::SurfaceColorSpace::ExtendedSrgbLinear,
                Some(hdr),
            )
        } else {
            let Some(&format) = caps
                .formats
                .iter()
                .find(|format| !format.is_srgb())
                .or_else(|| caps.formats.first())
            else {
                return Err(RenderError::Unsupported(
                    "the surface offers no format".into(),
                ));
            };
            (format, ::wgpu::SurfaceColorSpace::Auto, None)
        };
        let render_format = format.remove_srgb_suffix();
        let mode = choose_present_mode(&caps.present_modes);
        let alpha_mode = caps
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(::wgpu::CompositeAlphaMode::Auto);
        Ok(SurfaceSetup {
            config: ::wgpu::SurfaceConfiguration {
                usage: ::wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                color_space,
                width: width.max(1),
                height: height.max(1),
                present_mode: to_wgpu_mode(mode),
                desired_maximum_frame_latency: 1,
                alpha_mode,
                view_formats: if render_format == format {
                    Vec::new()
                } else {
                    vec![render_format]
                },
            },
            render_format,
            mode,
            hdr,
        })
    }
}

pub fn configure_surface(
    surface: &::wgpu::Surface<'_>,
    device: &::wgpu::Device,
    config: &::wgpu::SurfaceConfiguration,
) -> Result<(), RenderError> {
    let scope = device.push_error_scope(::wgpu::ErrorFilter::Validation);
    surface.configure(device, config);
    match pollster::block_on(scope.pop()) {
        None => Ok(()),
        Some(err) => Err(RenderError::SurfaceRejected(err.to_string())),
    }
}

pub fn acquire(
    surface: &::wgpu::Surface<'_>,
    device: &::wgpu::Device,
    config: &::wgpu::SurfaceConfiguration,
) -> Result<Acquired, RenderError> {
    for _ in 0..2 {
        match surface.get_current_texture() {
            ::wgpu::CurrentSurfaceTexture::Success(texture) => {
                return Ok(Acquired::Frame(texture));
            }
            ::wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                drop(texture);
                configure_surface(surface, device, config)?;
            }
            ::wgpu::CurrentSurfaceTexture::Outdated => configure_surface(surface, device, config)?,
            ::wgpu::CurrentSurfaceTexture::Timeout | ::wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(Acquired::Skip);
            }
            ::wgpu::CurrentSurfaceTexture::Lost => return Err(RenderError::SurfaceLost),
            ::wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderError::Backend(
                    "validation error while acquiring the surface image".into(),
                ));
            }
        }
    }
    Ok(Acquired::Skip)
}
