use super::*;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Server {
    pub(super) server: Option<String>,
}

impl Server {
    pub(super) fn options(self) -> ServerOptions {
        ServerOptions {
            server: self.server,
            trust_fingerprint: None,
            tcp_port: None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct SignIn {
    pub(super) server: String,
    pub(super) username: String,
    pub(super) password: String,
    #[serde(default)]
    pub(super) invitation: Option<String>,
    #[serde(default)]
    pub(super) display_name: Option<String>,
    #[serde(default)]
    pub(super) trust_fingerprint: Option<String>,
    #[serde(default)]
    pub(super) tcp_port: Option<u16>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Probe {
    pub(super) url: String,
    #[serde(default)]
    pub(super) tcp_port: Option<u16>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Username {
    pub(super) username: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Id {
    pub(super) id: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct Key {
    pub(super) key: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct ImageId {
    pub(super) id: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct User {
    pub(super) user: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct Avatar {
    pub(super) user: u64,
    pub(super) version: u64,
    #[serde(default)]
    pub(super) server: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Route {
    pub(super) gateway: Option<std::net::Ipv4Addr>,
    #[serde(default)]
    pub(super) mtu: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Roots {
    pub(super) pem: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Join {
    pub(super) code: String,
    #[serde(default)]
    pub(super) server: Option<String>,
    #[serde(default)]
    pub(super) mic: bool,
    pub(super) muted: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct Decoders {
    pub(super) decoders: Vec<AndroidDecoderInfo>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Gestures {
    pub(super) touch_slop: f32,
    pub(super) tap_timeout_ms: u64,
    pub(super) long_press_timeout_ms: u64,
    pub(super) double_tap_timeout_ms: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct Mode {
    pub(super) mode: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Text {
    pub(super) text: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Volume {
    pub(super) percent: u32,
}

#[derive(Debug, Deserialize)]
pub(super) struct Muted {
    pub(super) muted: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct Paused {
    pub(super) paused: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct UpdateCheck {
    #[serde(default)]
    pub(super) manual: bool,
    #[serde(default)]
    pub(super) extra: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct On {
    pub(super) on: bool,
}
