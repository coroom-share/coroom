use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

#[derive(Debug)]
pub struct EisSocket {
    #[cfg(unix)]
    pub fd: std::os::fd::OwnedFd,
    pub area: SharedArea,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SharedArea {
    #[default]
    Unknown,
    Monitor {
        x: i32,
        y: i32,
        mapping_id: Option<String>,
    },
    Window {
        width: u32,
        height: u32,
    },
}

#[derive(Debug)]
pub struct RemoteDesktopShare {
    pub(crate) rx: Receiver<Result<EisSocket, String>>,
}

impl RemoteDesktopShare {
    pub fn wait(self, timeout: Duration) -> Result<EisSocket, String> {
        match self.rx.recv_timeout(timeout) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                Err("the RemoteDesktop portal did not answer in time".to_owned())
            }
            Err(RecvTimeoutError::Disconnected) => {
                Err("the capture ended without opening the portal session".to_owned())
            }
        }
    }
}
