use super::*;

pub(super) struct PortalGuard {
    pub(super) stop: Option<tokio::sync::oneshot::Sender<()>>,
}

impl Drop for PortalGuard {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

pub(super) fn portal_error(err: ashpd::Error) -> String {
    match err {
        ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled) => {
            "the user did not grant remote control (RemoteDesktop portal)".to_owned()
        }
        ashpd::Error::PortalNotFound(_) => {
            "there is no RemoteDesktop portal on this desktop".into()
        }
        ashpd::Error::RequiresVersion(need, have) => format!(
            "the RemoteDesktop portal is version {have} and libei needs {need} \
             (xdg-desktop-portal 1.17 or later)"
        ),
        ashpd::Error::Zbus(err) => {
            format!("could not talk to the portal over the D-Bus session bus ({err})")
        }
        other => format!("portal RemoteDesktop: {other}"),
    }
}

pub(super) fn own_portal() -> Result<(OwnedFd, PortalGuard), String> {
    use ashpd::desktop::PersistMode;
    use ashpd::desktop::remote_desktop::{DeviceType, RemoteDesktop, SelectDevicesOptions};

    let (ready_tx, ready_rx) = mpsc::channel::<Result<OwnedFd, String>>();
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    thread::Builder::new()
        .name("input-portal".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(err) => {
                    let _ = ready_tx.send(Err(format!("portal runtime: {err}")));
                    return;
                }
            };
            runtime.block_on(async move {
                let opened = async {
                    let proxy = RemoteDesktop::new().await.map_err(portal_error)?;
                    let session = proxy
                        .create_session(Default::default())
                        .await
                        .map_err(portal_error)?;
                    proxy
                        .select_devices(
                            &session,
                            SelectDevicesOptions::default()
                                .set_devices(DeviceType::Keyboard | DeviceType::Pointer)
                                .set_persist_mode(PersistMode::DoNot),
                        )
                        .await
                        .map_err(portal_error)?
                        .response()
                        .map_err(portal_error)?;
                    proxy
                        .start(&session, None, Default::default())
                        .await
                        .map_err(portal_error)?
                        .response()
                        .map_err(portal_error)?;
                    let fd = proxy
                        .connect_to_eis(&session, Default::default())
                        .await
                        .map_err(portal_error)?;
                    Ok::<_, String>((fd, proxy, session))
                };
                match opened.await {
                    Ok((fd, _proxy, session)) => {
                        if ready_tx.send(Ok(fd)).is_ok() {
                            let _ = stop_rx.await;
                        }
                        let _ = session.close().await;
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                    }
                }
            });
        })
        .map_err(|err| format!("could not create the portal thread: {err}"))?;
    let fd = ready_rx
        .recv()
        .map_err(|_| "the portal thread ended without answering".to_owned())??;
    Ok((
        fd,
        PortalGuard {
            stop: Some(stop_tx),
        },
    ))
}

pub(super) enum EiBackend {
    Idle(Option<EisProvider>),
    Connecting(mpsc::Receiver<Result<EiInput, String>>),
    Ready(EiInput),
    Failed(String),
}

impl EiBackend {
    pub(super) fn start(&mut self) {
        let EiBackend::Idle(provider) = self else {
            return;
        };
        let provider = provider.take();
        let (tx, rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("ei-connection".into())
            .spawn(move || {
                let connected = match provider {
                    Some(provider) => provider()
                        .and_then(|EisConnection { fd, area }| EiInput::connect(fd, area, None)),
                    None => own_portal().and_then(|(fd, guard)| {
                        EiInput::connect(fd, PointerArea::Unknown, Some(guard))
                    }),
                };
                let _ = tx.send(connected);
            });
        *self = match spawned {
            Ok(_) => EiBackend::Connecting(rx),
            Err(err) => EiBackend::Failed(format!("could not create the EI thread: {err}")),
        };
    }

    pub(super) fn ready(&mut self) -> Result<&EiInput, InputError> {
        self.start();
        if let EiBackend::Connecting(rx) = self {
            match rx.try_recv() {
                Ok(Ok(input)) => *self = EiBackend::Ready(input),
                Ok(Err(err)) => *self = EiBackend::Failed(err),
                Err(mpsc::TryRecvError::Empty) => {
                    return Err(InputError::NotReady(
                        "waiting for the user to accept the RemoteDesktop portal".into(),
                    ));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    *self = EiBackend::Failed("the EI thread ended without answering".into());
                }
            }
        }
        match self {
            EiBackend::Ready(input) => Ok(input),
            EiBackend::Failed(err) => Err(InputError::Unsupported(err.clone())),
            EiBackend::Idle(_) | EiBackend::Connecting(_) => Err(InputError::NotReady(
                "connecting to the RemoteDesktop portal".into(),
            )),
        }
    }
}
