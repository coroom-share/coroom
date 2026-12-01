use std::sync::{Mutex, PoisonError};

use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
    ID3D11DeviceContext,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;
use windows::core::Interface;

use super::backend;
use crate::CaptureError;

fn create_device() -> Result<(ID3D11Device, ID3D11DeviceContext), CaptureError> {
    let mut device = None;
    let mut context = None;
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    }
    .map_err(|err| backend("D3D11CreateDevice", err))?;
    match (device, context) {
        (Some(device), Some(context)) => Ok((device, context)),
        _ => Err(CaptureError::Backend(
            "D3D11CreateDevice returned no device".into(),
        )),
    }
}

pub(super) fn shared_device() -> Result<(ID3D11Device, ID3D11DeviceContext), CaptureError> {
    static SHARED: Mutex<Option<(ID3D11Device, ID3D11DeviceContext)>> = Mutex::new(None);
    let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((device, context)) = shared.as_ref() {
        if unsafe { device.GetDeviceRemovedReason() }.is_ok() {
            return Ok((device.clone(), context.clone()));
        }
        tracing::warn!("the capture D3D11 device was lost; creating another one");
    }
    let created = create_device()?;
    *shared = Some(created.clone());
    Ok(created)
}

pub(super) fn winrt_device(device: &ID3D11Device) -> Result<IDirect3DDevice, CaptureError> {
    let dxgi: IDXGIDevice = device.cast().map_err(|err| backend("IDXGIDevice", err))?;
    let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }
        .map_err(|err| backend("CreateDirect3D11DeviceFromDXGIDevice", err))?;
    inspectable
        .cast()
        .map_err(|err| backend("IDirect3DDevice", err))
}
