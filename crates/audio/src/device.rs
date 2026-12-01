use std::fmt;
use std::time::Instant;

use crate::apps;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlatformProcessing {
    pub echo_cancellation: bool,
    pub noise_suppression: bool,
    pub gain_control: bool,
}

impl PlatformProcessing {
    pub const NONE: PlatformProcessing = PlatformProcessing {
        echo_cancellation: false,
        noise_suppression: false,
        gain_control: false,
    };
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeviceCounters {
    pub underruns: u64,
    pub overruns: u64,
}

pub type Render = Box<dyn FnMut(&mut [i16], Instant) + Send>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameCapture {
    None,
    System,
    App(String),
    Process(u32),
    Apps(apps::AppFilter),
}

impl fmt::Display for GameCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameCapture::None => f.write_str("no game audio"),
            GameCapture::System => f.write_str("system output"),
            GameCapture::App(name) => write!(f, "application \"{name}\""),
            GameCapture::Process(pid) => write!(f, "process {pid} and its children"),
            GameCapture::Apps(apps::AppFilter::AllExcept(excluded)) if excluded.is_empty() => {
                f.write_str("all applications")
            }
            GameCapture::Apps(apps::AppFilter::AllExcept(excluded)) => {
                write!(f, "all applications except {}", excluded.join(", "))
            }
            GameCapture::Apps(apps::AppFilter::Only(included)) => {
                write!(f, "only {}", included.join(", "))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Source,
    Sink,
    Application,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub name: String,
    pub description: String,
    pub kind: DeviceKind,
    pub default: bool,
}
