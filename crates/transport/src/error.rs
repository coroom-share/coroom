use std::fmt;
use std::io;

use coroom_proto::codec::CodecError;
use coroom_proto::media::ProtoError;
use coroom_proto::signal::ErrorCode;
#[derive(Debug)]
pub enum TransportError {
    Io(io::Error),
    Connect(quinn::ConnectError),
    Connection(quinn::ConnectionError),
    Write(quinn::WriteError),
    Read(quinn::ReadExactError),
    Datagram(quinn::SendDatagramError),
    Tls(String),
    Proto(ProtoError),
    Codec(CodecError),
    Protocol(String),
    FrameTooLarge(usize),
    Timeout(&'static str),
    Closed,
    Rejected {
        code: ErrorCode,
        message: String,
    },
    Unreachable,
    InvalidUrl(String),
    Api {
        status: u16,
        code: String,
        message: String,
    },
}

impl TransportError {
    pub fn is_certificate_rejected(&self) -> bool {
        match self {
            TransportError::Tls(_) => true,
            TransportError::Connection(_) | TransportError::Connect(_) => {
                self.to_string().contains("invalid peer certificate")
            }
            _ => false,
        }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::Io(err) => write!(f, "network error: {err}"),
            TransportError::Connect(err) => write!(f, "could not start the QUIC connection: {err}"),
            TransportError::Connection(err) => write!(f, "QUIC connection lost: {err}"),
            TransportError::Write(err) => write!(f, "could not write to the stream: {err}"),
            TransportError::Read(err) => write!(f, "could not read from the stream: {err}"),
            TransportError::Datagram(err) => write!(f, "could not send the datagram: {err}"),
            TransportError::Tls(err) => write!(f, "invalid TLS configuration: {err}"),
            TransportError::Proto(err) => write!(f, "invalid media datagram: {err}"),
            TransportError::Codec(err) => write!(f, "{err}"),
            TransportError::Protocol(err) => write!(f, "protocol error: {err}"),
            TransportError::FrameTooLarge(len) => {
                write!(f, "frame of {len} bytes is too large for a group")
            }
            TransportError::Timeout(what) => write!(f, "timed out: {what}"),
            TransportError::Closed => f.write_str("the other end closed the connection"),
            TransportError::Rejected { code, message } => {
                write!(f, "the server rejected the request ({code}): {message}")
            }
            TransportError::Unreachable => {
                f.write_str("could not reach the peer either directly or through the server relay")
            }
            TransportError::InvalidUrl(err) => write!(f, "invalid server URL: {err}"),
            TransportError::Api { message, .. } => f.write_str(message),
        }
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            TransportError::Io(err) => Some(err),
            TransportError::Connect(err) => Some(err),
            TransportError::Connection(err) => Some(err),
            TransportError::Write(err) => Some(err),
            TransportError::Read(err) => Some(err),
            TransportError::Datagram(err) => Some(err),
            TransportError::Proto(err) => Some(err),
            TransportError::Codec(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for TransportError {
    fn from(err: io::Error) -> Self {
        TransportError::Io(err)
    }
}

impl From<quinn::ConnectError> for TransportError {
    fn from(err: quinn::ConnectError) -> Self {
        TransportError::Connect(err)
    }
}

impl From<quinn::ConnectionError> for TransportError {
    fn from(err: quinn::ConnectionError) -> Self {
        TransportError::Connection(err)
    }
}

impl From<quinn::WriteError> for TransportError {
    fn from(err: quinn::WriteError) -> Self {
        TransportError::Write(err)
    }
}

impl From<quinn::ReadExactError> for TransportError {
    fn from(err: quinn::ReadExactError) -> Self {
        match err {
            quinn::ReadExactError::FinishedEarly(_) => TransportError::Closed,
            other => TransportError::Read(other),
        }
    }
}

impl From<quinn::SendDatagramError> for TransportError {
    fn from(err: quinn::SendDatagramError) -> Self {
        TransportError::Datagram(err)
    }
}

impl From<ProtoError> for TransportError {
    fn from(err: ProtoError) -> Self {
        TransportError::Proto(err)
    }
}

impl From<CodecError> for TransportError {
    fn from(err: CodecError) -> Self {
        TransportError::Codec(err)
    }
}

impl From<rustls::Error> for TransportError {
    fn from(err: rustls::Error) -> Self {
        TransportError::Tls(err.to_string())
    }
}
