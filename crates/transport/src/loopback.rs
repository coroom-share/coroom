use std::fmt;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use coroom_proto::media::{ObjectHeader, ProtoError};

mod fragment;
mod reassembler;

pub use fragment::Fragmenter;
pub use reassembler::Reassembler;

pub const MAX_FRAMES_IN_FLIGHT: usize = 8;

pub const MAX_FRAME_LEN: usize = u16::MAX as usize * ObjectHeader::MAX_PAYLOAD;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteFrame {
    pub frame_id: u32,
    pub keyframe: bool,
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub enum LoopbackError {
    Io(io::Error),
    Proto(ProtoError),
    FrameTooLarge(usize),
}

impl fmt::Display for LoopbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoopbackError::Io(err) => write!(f, "local UDP socket error: {err}"),
            LoopbackError::Proto(err) => write!(f, "invalid datagram: {err}"),
            LoopbackError::FrameTooLarge(len) => {
                write!(
                    f,
                    "frame of {len} bytes, the maximum is {MAX_FRAME_LEN} bytes"
                )
            }
        }
    }
}

impl std::error::Error for LoopbackError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoopbackError::Io(err) => Some(err),
            LoopbackError::Proto(err) => Some(err),
            LoopbackError::FrameTooLarge(_) => None,
        }
    }
}

impl From<io::Error> for LoopbackError {
    fn from(err: io::Error) -> Self {
        LoopbackError::Io(err)
    }
}

impl From<ProtoError> for LoopbackError {
    fn from(err: ProtoError) -> Self {
        LoopbackError::Proto(err)
    }
}

#[derive(Debug)]
pub struct UdpLoopback;

impl UdpLoopback {
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Result<(UdpSender, UdpReceiver), LoopbackError> {
        let localhost = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let send = UdpSocket::bind(localhost)?;
        let recv = UdpSocket::bind(localhost)?;
        send.connect(recv.local_addr()?)?;
        recv.connect(send.local_addr()?)?;
        Ok((
            UdpSender { socket: send },
            UdpReceiver {
                socket: recv,
                reassembler: Reassembler::new(),
                buffer: vec![0; ObjectHeader::MAX_PACKET + 1],
            },
        ))
    }
}

#[derive(Debug)]
pub struct UdpSender {
    socket: UdpSocket,
}

impl UdpSender {
    pub fn send_frame(
        &self,
        frame_id: u32,
        keyframe: bool,
        data: &[u8],
    ) -> Result<(), LoopbackError> {
        for packet in Fragmenter::fragment(frame_id, keyframe, data)? {
            self.socket.send(&packet)?;
        }
        Ok(())
    }

    pub fn local_addr(&self) -> Result<SocketAddr, LoopbackError> {
        Ok(self.socket.local_addr()?)
    }
}

#[derive(Debug)]
pub struct UdpReceiver {
    socket: UdpSocket,
    reassembler: Reassembler,
    buffer: Vec<u8>,
}

impl UdpReceiver {
    pub fn recv_frame(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<CompleteFrame>, LoopbackError> {
        let deadline = Instant::now() + timeout;
        loop {
            let Some(remaining) = deadline
                .checked_duration_since(Instant::now())
                .filter(|d| !d.is_zero())
            else {
                return Ok(None);
            };
            self.socket.set_read_timeout(Some(remaining))?;
            let len = match self.socket.recv(&mut self.buffer) {
                Ok(len) => len,
                Err(err)
                    if matches!(
                        err.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(None);
                }
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(err.into()),
            };
            if let Ok(Some(frame)) = self.reassembler.push(&self.buffer[..len]) {
                return Ok(Some(frame));
            }
        }
    }

    pub fn dropped(&self) -> u64 {
        self.reassembler.dropped()
    }

    pub fn local_addr(&self) -> Result<SocketAddr, LoopbackError> {
        Ok(self.socket.local_addr()?)
    }
}
