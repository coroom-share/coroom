use super::*;

pub(super) const BRAND_MARK: f32 = 44.0;

pub(super) const FORM_PADDING: f32 = space::L;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Servers,
    AddServer,
    SignIn,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Probe {
    #[default]
    Idle,
    Checking {
        url: String,
        since: Instant,
    },
    Done {
        url: String,
        probe: ServerProbe,
    },
    Failed(String),
}

impl Probe {
    pub fn is_checking(&self) -> bool {
        matches!(self, Probe::Checking { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FieldErrors {
    pub username: Option<String>,
    pub password: Option<String>,
    pub password2: Option<String>,
    pub code: Option<String>,
    pub device: Option<String>,
}

impl FieldErrors {
    pub fn is_empty(&self) -> bool {
        *self == FieldErrors::default()
    }
}

#[derive(Debug, Clone)]
pub struct State {
    pub step: Step,
    pub url: String,
    pub url_error: Option<String>,
    pub probe: Probe,
    pub trusted: bool,
    pub server: Option<ServerEntry>,
    pub username: String,
    pub password: String,
    pub password2: String,
    pub display_name: String,
    pub device: String,
    pub code: String,
    pub invitation: bool,
    pub busy: bool,
    pub restoring: bool,
    pub waiting_since: Instant,
    pub error: Option<String>,
    pub errors: FieldErrors,
    pub abandoned: u32,
}

impl State {
    pub fn new(settings: &Settings) -> Self {
        Self {
            step: if settings.servers.is_empty() {
                Step::AddServer
            } else {
                Step::Servers
            },
            url: String::new(),
            url_error: None,
            probe: Probe::Idle,
            trusted: false,
            server: None,
            username: String::new(),
            password: String::new(),
            password2: String::new(),
            display_name: String::new(),
            device: crate::account::device_name(),
            code: String::new(),
            invitation: false,
            busy: false,
            restoring: false,
            waiting_since: Instant::now(),
            error: None,
            errors: FieldErrors::default(),
            abandoned: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    AddServer,
    Choose(String),
    StayHere,
    Forget(String),
    Url(String),
    Check,
    Trust,
    Continue,
    Back,
    Username(String),
    Password(String),
    Password2(String),
    DisplayName(String),
    Device(String),
    Code(String),
    ToggleInvitation,
    Submit,
    CancelWait,
}
