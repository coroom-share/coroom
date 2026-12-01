use std::time::Duration;

use ashpd::desktop::remote_desktop::{DeviceType, RemoteDesktop};
use ashpd::enumflags2::BitFlags;

use super::portal::portal_error;

pub(super) fn portal() -> Result<(u32, BitFlags<DeviceType>), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())?;
    runtime.block_on(async {
        let probe = async {
            let proxy = RemoteDesktop::new().await.map_err(portal_error)?;
            let devices = proxy.available_device_types().await.unwrap_or_default();
            Ok::<_, String>((proxy.version(), devices))
        };
        tokio::time::timeout(Duration::from_secs(3), probe)
            .await
            .unwrap_or_else(|_| Err("the RemoteDesktop portal did not answer in time".into()))
    })
}

pub fn remote_control() -> Result<(), String> {
    let (version, devices) = portal()?;
    if version < 2 {
        return Err(format!(
            "RemoteDesktop portal version {version}: 2 is needed"
        ));
    }
    if !devices.contains(DeviceType::Keyboard | DeviceType::Pointer) {
        return Err("the RemoteDesktop portal offers no keyboard and pointer".into());
    }
    Ok(())
}

pub fn virtual_pads() -> Result<(), String> {
    std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .map(drop)
        .map_err(|err| format!("/dev/uinput: {err}"))
}
