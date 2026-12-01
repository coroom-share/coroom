use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoSupport {
    pub yuv444: Vec<(coroom_session::codec::Codec, String)>,
    pub hdr10: Vec<(coroom_session::codec::Codec, String)>,
    pub decode_yuv444: Vec<coroom_session::codec::Codec>,
    pub decode_hdr10: Vec<coroom_session::codec::Codec>,
    pub hdr_display: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateState {
    pub checking: bool,
    pub manual: bool,
    pub error: Option<String>,
    pub next_check: Option<Instant>,
    pub updater: Updater,
    pub protocol: Option<(String, ProtocolGap)>,
    pub probing_protocol: bool,
    pub protocol_asked: Option<String>,
    pub extra_check_at: Option<Instant>,
}

impl UpdateState {
    pub fn new(channel: crate::update::Channel, auto: bool) -> Self {
        Self {
            checking: false,
            manual: false,
            error: None,
            next_check: None,
            updater: Updater::new(channel, auto),
            protocol: None,
            probing_protocol: false,
            protocol_asked: None,
            extra_check_at: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    pub server: ServerEntry,
    pub username: String,
    pub display_name: String,
    pub user_id: u64,
    pub device: String,
    pub fingerprint: String,
    pub avatar: Option<u64>,
}

impl AccountInfo {
    pub fn host(&self) -> String {
        host_of(&self.server.url)
    }
}

pub fn host_of(url: &str) -> String {
    let rest = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    rest.split(['/', '?']).next().unwrap_or(rest).to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    pub from_user: u64,
    pub from_name: String,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Load<T> {
    #[default]
    Idle,
    Loading,
    Loaded(T),
    Failed(String),
}

impl<T> Load<T> {
    pub fn loaded(&self) -> Option<&T> {
        match self {
            Load::Loaded(value) => Some(value),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Load::Loading)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Home,
    Friends,
    Host,
    Settings,
    Account,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::Home,
        Page::Friends,
        Page::Host,
        Page::Settings,
        Page::Account,
    ];

    pub fn order(self) -> usize {
        match self {
            Page::Home => 0,
            Page::Friends => 1,
            Page::Host => 2,
            Page::Settings => 3,
            Page::Account => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageChange {
    pub at: Instant,
    pub from_below: bool,
}

pub(crate) const HISTORY: usize = 16;

pub(crate) const EXTRA_CHECK_BACKOFF: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ServerStatus {
    pub rtt_ms: Option<f64>,
    pub online: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Login,
    Main,
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Quit,
    Settings,
    Fullscreen,
    Escape,
    Go(Page),
    Back,
}
