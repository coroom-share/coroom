use crate::wgc::{WgcCapturer, list_windows, support_status};
use crate::{
    Backend, CaptureError, CaptureTarget, Capturer, PickedShare, RemoteDesktopShare,
    RestoreTokenSink, ShareChoice, ShareKind,
};

pub const BACKEND: Option<Backend> = Some(Backend::Wgc);

pub fn screen_capturer() -> Result<Box<dyn Capturer>, CaptureError> {
    Ok(Box::new(WgcCapturer::new()))
}

pub fn screen_capturer_sharing_input()
-> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    Ok((screen_capturer()?, None))
}

pub fn share_targets(kind: ShareKind) -> Result<Vec<CaptureTarget>, CaptureError> {
    match kind {
        ShareKind::Screen => WgcCapturer::new().targets(),
        ShareKind::App => list_windows(),
    }
}

pub fn screen_capturer_restoring(
    _restore_token: Option<String>,
    _on_token: Option<RestoreTokenSink>,
) -> Result<Box<dyn Capturer>, CaptureError> {
    screen_capturer()
}

pub fn share_capturer(
    choice: &ShareChoice,
    _on_token: Option<RestoreTokenSink>,
) -> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    let capturer: Box<dyn Capturer> = Box::new(WgcCapturer::new());
    Ok((crate::share::chosen(capturer, choice.target.as_ref()), None))
}

pub fn pick_share(_kind: ShareKind) -> Result<Option<PickedShare>, CaptureError> {
    Ok(None)
}

pub fn probe() -> Result<Option<String>, CaptureError> {
    support_status().map(Some)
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
