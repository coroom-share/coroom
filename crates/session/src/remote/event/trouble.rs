use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    ConnectionLost,
    ReconnectGaveUp,
    ServerLost,
    ServerUnreachable,
    NoVideo,
    EncoderStopped,
    EncoderFailed,
    ControllerDisconnected,
    AudioDeviceLost { output: bool, fell_back: bool },
}

impl Trouble {
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            Trouble::ReconnectGaveUp | Trouble::ServerUnreachable | Trouble::EncoderFailed
        )
    }

    pub fn replaces(&self) -> Option<Trouble> {
        match self {
            Trouble::ReconnectGaveUp => Some(Trouble::ConnectionLost),
            Trouble::ServerUnreachable => Some(Trouble::ServerLost),
            Trouble::EncoderFailed => Some(Trouble::EncoderStopped),
            _ => None,
        }
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::ConnectionLost => f.write_str("connection lost"),
            Trouble::ReconnectGaveUp => f.write_str("could not reconnect to the room"),
            Trouble::ServerLost => f.write_str("server lost, retrying"),
            Trouble::ServerUnreachable => f.write_str("server unreachable"),
            Trouble::NoVideo => f.write_str("no video, retrying"),
            Trouble::EncoderStopped => f.write_str("video encoder stopped, restarting"),
            Trouble::EncoderFailed => f.write_str("video encoder failed"),
            Trouble::ControllerDisconnected => f.write_str("controller disconnected"),
            Trouble::AudioDeviceLost { output, fell_back } => {
                let which = if *output { "output" } else { "microphone" };
                let then = if *fell_back {
                    ", using the system default"
                } else {
                    ""
                };
                write!(f, "audio {which} lost{then}")
            }
        }
    }
}
