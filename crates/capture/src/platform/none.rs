use crate::{
    Backend, CaptureError, CaptureTarget, Capturer, PickedShare, RemoteDesktopShare,
    RestoreTokenSink, ShareChoice, ShareKind,
};

pub const BACKEND: Option<Backend> = None;

pub fn screen_capturer() -> Result<Box<dyn Capturer>, CaptureError> {
    Err(CaptureError::Unsupported(
        "this binary includes no screen capture for this system".into(),
    ))
}

pub fn screen_capturer_sharing_input()
-> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    Ok((screen_capturer()?, None))
}

pub fn share_targets(_kind: ShareKind) -> Result<Vec<CaptureTarget>, CaptureError> {
    Ok(Vec::new())
}

pub fn screen_capturer_restoring(
    _restore_token: Option<String>,
    _on_token: Option<RestoreTokenSink>,
) -> Result<Box<dyn Capturer>, CaptureError> {
    screen_capturer()
}

pub fn share_capturer(
    _choice: &ShareChoice,
    _on_token: Option<RestoreTokenSink>,
) -> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    Ok((screen_capturer()?, None))
}

pub fn pick_share(_kind: ShareKind) -> Result<Option<PickedShare>, CaptureError> {
    Ok(None)
}

pub fn probe() -> Result<Option<String>, CaptureError> {
    Ok(None)
}

pub fn share_capturer_with_input(
    choice: &ShareChoice,
    _input_token: Option<String>,
    on_token: Option<RestoreTokenSink>,
) -> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    share_capturer(choice, on_token)
}

pub fn allow_remote_control() -> Result<Option<String>, crate::RemoteControlDenied> {
    Ok(None)
}
