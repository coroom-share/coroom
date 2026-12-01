use std::fmt;

use super::{create_instance, select_adapter};
use crate::RenderError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterSummary {
    pub name: String,
    pub backend: String,
    pub device_type: String,
    pub driver: String,
}

impl AdapterSummary {
    pub fn from_info(info: &::wgpu::AdapterInfo) -> Self {
        let device_type = match info.device_type {
            ::wgpu::DeviceType::DiscreteGpu => "dedicated GPU",
            ::wgpu::DeviceType::IntegratedGpu => "integrated GPU",
            ::wgpu::DeviceType::VirtualGpu => "virtual GPU",
            ::wgpu::DeviceType::Cpu => "CPU (software)",
            ::wgpu::DeviceType::Other => "other",
        };
        let driver = [info.driver.as_str(), info.driver_info.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        Self {
            name: info.name.clone(),
            backend: format!("{:?}", info.backend),
            device_type: device_type.to_owned(),
            driver,
        }
    }
}

impl fmt::Display for AdapterSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}, {}", self.name, self.backend, self.device_type)?;
        if !self.driver.is_empty() {
            write!(f, ", {}", self.driver)?;
        }
        f.write_str(")")
    }
}

pub fn probe_adapter() -> Result<AdapterSummary, RenderError> {
    let instance = create_instance(None);
    let adapter = pollster::block_on(select_adapter(&instance, None))?;
    Ok(AdapterSummary::from_info(&adapter.get_info()))
}
