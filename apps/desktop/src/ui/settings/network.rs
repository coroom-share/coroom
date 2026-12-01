use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Input {
    pub shortcuts: Shortcuts,
    pub preferred_slot: u8,
    pub pad: PadChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Network {
    pub force_relay: bool,
    pub local_port: u16,
    pub port_mapping: bool,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            force_relay: false,
            local_port: 0,
            port_mapping: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    pub check: bool,
    pub interval_hours: u32,
    pub last_check: Option<u64>,
    pub auto: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            check: true,
            interval_hours: 24,
            last_check: None,
            auto: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEntry {
    pub url: String,
    #[serde(default)]
    pub fingerprint: Option<String>,
    #[serde(default)]
    pub tcp_port: Option<u16>,
    #[serde(default)]
    pub username: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownPeer {
    pub name: String,
    pub fingerprint: String,
    pub safety_number: String,
}
