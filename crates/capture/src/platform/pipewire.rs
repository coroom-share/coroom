pub use crate::pipewire::allow_remote_control;
use crate::pipewire::{PipeWireCapturer, pick, portal_status};
use crate::{
    Backend, CaptureError, CaptureTarget, Capturer, PickedShare, RemoteDesktopShare,
    RestoreTokenSink, ShareChoice, ShareKind,
};

pub const BACKEND: Option<Backend> = Some(Backend::PipeWire);

pub fn screen_capturer() -> Result<Box<dyn Capturer>, CaptureError> {
    Ok(Box::new(PipeWireCapturer::new()))
}

pub fn screen_capturer_sharing_input()
-> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    let mut capturer = PipeWireCapturer::new();
    let share = capturer.share_remote_desktop();
    Ok((Box::new(capturer), Some(share)))
}

pub fn share_targets(_kind: ShareKind) -> Result<Vec<CaptureTarget>, CaptureError> {
    Ok(Vec::new())
}

pub fn screen_capturer_restoring(
    restore_token: Option<String>,
    on_token: Option<RestoreTokenSink>,
) -> Result<Box<dyn Capturer>, CaptureError> {
    Ok(Box::new(
        PipeWireCapturer::new()
            .restoring(restore_token)
            .reporting_token(on_token),
    ))
}

pub fn share_capturer(
    choice: &ShareChoice,
    on_token: Option<RestoreTokenSink>,
) -> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    let mut capturer = PipeWireCapturer::new()
        .with_kind(choice.kind)
        .restoring(choice.restore_token.clone())
        .reporting_token(on_token);
    let share = capturer.share_remote_desktop();
    Ok((Box::new(capturer), Some(share)))
}

pub fn share_capturer_with_input(
    choice: &ShareChoice,
    input_token: Option<String>,
    on_token: Option<RestoreTokenSink>,
) -> Result<(Box<dyn Capturer>, Option<RemoteDesktopShare>), CaptureError> {
    let mut capturer = PipeWireCapturer::new()
        .with_kind(choice.kind)
        .restoring(choice.restore_token.clone())
        .restoring_input(input_token)
        .reporting_token(on_token);
    let share = capturer.share_remote_desktop();
    Ok((Box::new(capturer), Some(share)))
}

pub fn pick_share(kind: ShareKind) -> Result<Option<PickedShare>, CaptureError> {
    pick(kind).map(Some)
}

pub fn probe() -> Result<Option<String>, CaptureError> {
    portal_status().map(Some)
}
