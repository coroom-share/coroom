use std::net::SocketAddr;
use std::time::Duration;

use coroom_transport::ServerTrust;
use coroom_transport::media::PacingConfig;

use super::QUALITY_PROBE;

#[derive(Debug, Clone)]
pub struct RemoteConfig {
    pub server_url: String,
    pub token: String,
    pub trust: ServerTrust,
    pub force_relay: bool,
    pub port_mapping: bool,
    pub bind: Option<SocketAddr>,
    pub punch_timeout: Duration,
    pub advertise_candidates: Option<Vec<SocketAddr>>,
    pub room_name: String,
    pub guests_muted: bool,
    pub quality_probe: Duration,
    pub accept_yuv444: bool,
    pub accept_hdr: bool,
    pub can_host: bool,
    #[cfg(debug_assertions)]
    pub insecure_no_sframe: bool,
    pub pacing: PacingConfig,
}

impl RemoteConfig {
    pub fn new(
        server_url: impl Into<String>,
        token: impl Into<String>,
        trust: ServerTrust,
    ) -> Self {
        Self {
            server_url: server_url.into(),
            token: token.into(),
            trust,
            force_relay: false,
            port_mapping: true,
            bind: None,
            punch_timeout: coroom_transport::connect::PUNCH_TIMEOUT,
            advertise_candidates: None,
            room_name: "coroom room".to_owned(),
            guests_muted: false,
            quality_probe: QUALITY_PROBE,
            accept_yuv444: false,
            accept_hdr: false,
            can_host: true,
            #[cfg(debug_assertions)]
            insecure_no_sframe: false,
            pacing: PacingConfig::default(),
        }
    }

    pub fn sframe(&self) -> bool {
        #[cfg(debug_assertions)]
        {
            !self.insecure_no_sframe
        }
        #[cfg(not(debug_assertions))]
        {
            true
        }
    }
}
