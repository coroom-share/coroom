use coroom_session::remote::Trouble;

pub(super) fn trouble_kind(trouble: &Trouble) -> Option<&'static str> {
    Some(match trouble {
        Trouble::ConnectionLost => "connection_lost",
        Trouble::ReconnectGaveUp => "reconnect_gave_up",
        Trouble::NoVideo => "no_video",
        Trouble::ControllerDisconnected => "controller_disconnected",
        Trouble::AudioDeviceLost { .. } => "audio_device_lost",
        Trouble::ServerLost
        | Trouble::ServerUnreachable
        | Trouble::EncoderStopped
        | Trouble::EncoderFailed => return None,
    })
}

pub(super) fn shown(trouble: &Trouble, active: bool) -> bool {
    active
        && !matches!(
            trouble,
            Trouble::AudioDeviceLost {
                fell_back: true,
                ..
            }
        )
}
