use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteControlError {
    Refused,
    Unavailable(String),
}

impl fmt::Display for RemoteControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RemoteControlError::Refused => f.write_str("remote control was refused"),
            RemoteControlError::Unavailable(why) => {
                write!(f, "remote control is not available: {why}")
            }
        }
    }
}

impl std::error::Error for RemoteControlError {}

pub fn allow_remote_control() -> Result<Option<String>, RemoteControlError> {
    coroom_capture::allow_remote_control().map_err(|denied| match denied {
        coroom_capture::RemoteControlDenied::Refused => RemoteControlError::Refused,
        coroom_capture::RemoteControlDenied::Failed(why) => RemoteControlError::Unavailable(why),
    })
}
