use std::os::fd::OwnedFd;

use ashpd::desktop::remote_desktop::{DeviceType, RemoteDesktop, SelectDevicesOptions};
use ashpd::desktop::{PersistMode, ResponseError, Session};

use super::DIALOG_TIMEOUT;
use crate::{EisSocket, SharedArea};

pub(super) type EisSender = std::sync::mpsc::Sender<Result<EisSocket, String>>;

pub(super) struct InputSession {
    _proxy: RemoteDesktop,
    pub(super) session: Session<RemoteDesktop>,
}

fn remote_desktop_error(err: ashpd::Error) -> String {
    match err {
        ashpd::Error::Response(ResponseError::Cancelled) => {
            "the user did not grant remote control (RemoteDesktop portal)".to_owned()
        }
        ashpd::Error::PortalNotFound(_) => "this desktop has no RemoteDesktop portal".into(),
        ashpd::Error::RequiresVersion(need, have) => format!(
            "the RemoteDesktop portal is version {have} and libei needs {need} \
             (xdg-desktop-portal 1.17 or later)"
        ),
        other => format!("RemoteDesktop portal: {other}"),
    }
}

async fn open_input(
    restore_token: Option<&str>,
) -> Result<(InputSession, OwnedFd, Option<String>), ashpd::Error> {
    let remote = RemoteDesktop::new().await?;
    let session = remote.create_session(Default::default()).await?;
    let mut devices =
        SelectDevicesOptions::default().set_devices(DeviceType::Keyboard | DeviceType::Pointer);
    if remote.version() >= 2 {
        devices = devices
            .set_persist_mode(PersistMode::ExplicitlyRevoked)
            .set_restore_token(restore_token);
    }
    remote.select_devices(&session, devices).await?.response()?;
    let selected = remote
        .start(&session, None, Default::default())
        .await?
        .response()?;
    let token = selected.restore_token().map(str::to_owned);
    let fd = remote.connect_to_eis(&session, Default::default()).await?;
    Ok((
        InputSession {
            _proxy: remote,
            session,
        },
        fd,
        token,
    ))
}

pub(super) async fn connect_input(
    eis: &EisSender,
    restore_token: Option<&str>,
    area: SharedArea,
) -> (Option<InputSession>, Option<String>) {
    let opened = tokio::time::timeout(DIALOG_TIMEOUT, open_input(restore_token))
        .await
        .unwrap_or_else(|_| Err(ashpd::Error::Response(ResponseError::Other)));
    match opened {
        Ok((session, fd, token)) => {
            let _ = eis.send(Ok(EisSocket { fd, area }));
            (Some(session), token)
        }
        Err(err) => {
            let reason = remote_desktop_error(err);
            tracing::warn!(
                %reason,
                "RemoteDesktop portal failed; sharing the screen only"
            );
            let _ = eis.send(Err(reason));
            (None, None)
        }
    }
}
