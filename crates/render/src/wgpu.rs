#![allow(unsafe_code)]

mod adapter;
mod context;
mod device;
mod import;
mod plan;
mod queues;
mod surface;

use crate::RenderError;

pub use adapter::{AdapterSummary, probe_adapter};
pub use context::GpuContext;
pub use import::VideoImporter;
pub use plan::{probe_zero_copy, unused_label};
pub use queues::{QueueFamilyInfo, plan_queue_families};
pub use surface::{
    Acquired, HdrSurface, SurfaceSetup, acquire, choose_present_mode, configure_surface,
};

pub fn create_instance(
    display: Option<Box<dyn ::wgpu::wgt::WgpuHasDisplayHandle>>,
) -> ::wgpu::Instance {
    let base = match display {
        Some(display) => ::wgpu::InstanceDescriptor::new_with_display_handle(display),
        None => ::wgpu::InstanceDescriptor::new_without_display_handle(),
    };
    ::wgpu::Instance::new(
        ::wgpu::InstanceDescriptor {
            backends: ::wgpu::Backends::PRIMARY,
            ..base
        }
        .with_env(),
    )
}

fn adapter_rank(info: &::wgpu::AdapterInfo) -> (bool, bool, u8) {
    let device = match info.device_type {
        ::wgpu::DeviceType::DiscreteGpu => 0,
        ::wgpu::DeviceType::IntegratedGpu => 1,
        ::wgpu::DeviceType::VirtualGpu => 2,
        ::wgpu::DeviceType::Other => 3,
        ::wgpu::DeviceType::Cpu => 4,
    };
    (
        info.device_type == ::wgpu::DeviceType::Cpu,
        info.backend != ::wgpu::Backend::Vulkan,
        device,
    )
}

pub async fn select_adapter(
    instance: &::wgpu::Instance,
    surface: Option<&::wgpu::Surface<'_>>,
) -> Result<::wgpu::Adapter, RenderError> {
    let best = instance
        .enumerate_adapters(::wgpu::Backends::all())
        .await
        .into_iter()
        .filter(|adapter| surface.is_none_or(|surface| adapter.is_surface_supported(surface)))
        .min_by_key(|adapter| adapter_rank(&adapter.get_info()));
    if let Some(adapter) = best {
        return Ok(adapter);
    }
    instance
        .request_adapter(&::wgpu::RequestAdapterOptions {
            power_preference: ::wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|err| RenderError::Unsupported(format!("no graphics adapter: {err}")))
}

pub fn optional_features(adapter: &::wgpu::Adapter) -> ::wgpu::Features {
    adapter.features() & ::wgpu::Features::TEXTURE_FORMAT_16BIT_NORM
}

pub async fn request_device(
    adapter: &::wgpu::Adapter,
) -> Result<(::wgpu::Device, ::wgpu::Queue), RenderError> {
    adapter
        .request_device(&::wgpu::DeviceDescriptor {
            label: Some("coroom"),
            required_features: optional_features(adapter),
            required_limits: ::wgpu::Limits::default().using_resolution(adapter.limits()),
            ..Default::default()
        })
        .await
        .map_err(|err| RenderError::Backend(format!("could not open the device: {err}")))
}
