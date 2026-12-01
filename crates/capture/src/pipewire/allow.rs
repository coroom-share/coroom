use ashpd::desktop::remote_desktop::{DeviceType, RemoteDesktop, SelectDevicesOptions};
use ashpd::desktop::{PersistMode, ResponseError};

use super::DIALOG_TIMEOUT;
use super::portal::runtime;
use crate::RemoteControlDenied;

async fn ask() -> Result<Option<String>, ashpd::Error> {
    let remote = RemoteDesktop::new().await?;
    if remote.version() < 2 {
        return Err(ashpd::Error::RequiresVersion(2, remote.version()));
    }
    let session = remote.create_session(Default::default()).await?;
    let devices = SelectDevicesOptions::default()
        .set_devices(DeviceType::Keyboard | DeviceType::Pointer)
        .set_persist_mode(PersistMode::ExplicitlyRevoked);
    remote.select_devices(&session, devices).await?.response()?;
    let started = remote
        .start(&session, None, Default::default())
        .await?
        .response()?;
    let token = started.restore_token().map(str::to_owned);
    let _ = session.close().await;
    Ok(token)
}

pub fn allow_remote_control() -> Result<Option<String>, RemoteControlDenied> {
    let runtime = runtime().map_err(|err| RemoteControlDenied::Failed(err.to_string()))?;
    let answer = runtime.block_on(async {
        tokio::time::timeout(DIALOG_TIMEOUT, ask())
            .await
            .unwrap_or(Err(ashpd::Error::Response(ResponseError::Other)))
    });
    match answer {
        Ok(token) => Ok(token),
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Err(RemoteControlDenied::Refused),
        Err(err) => Err(RemoteControlDenied::Failed(format!(
            "RemoteDesktop portal: {err}"
        ))),
    }
}
