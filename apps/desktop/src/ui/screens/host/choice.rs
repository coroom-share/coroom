use super::*;

pub const REFRESH: Duration = Duration::from_secs(2);

pub(super) const CHAT_WIDTH: f32 = 320.0;

pub(super) const THUMB_WIDTH: f32 = 160.0;

pub(super) const PREVIEW_WIDTH: f32 = 192.0;

pub(super) const COPIED: Duration = Duration::from_millis(1_500);

pub(super) const TIME_BAR: f32 = 3.0;

pub(super) const LIFT: f32 = 2.0;

pub(super) const TARGET_LABEL_CHARS: usize = 34;

pub(super) const TARGET_LABEL_CHARS_ROOM: usize = 76;

pub(super) const TARGET_LABEL_CHARS_ROOM_COMPACT: usize = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceChoice {
    #[default]
    Screen,
    App,
    Synthetic,
    Nothing,
}

impl SourceChoice {
    pub fn kind(self) -> ShareKind {
        match self {
            SourceChoice::App => ShareKind::App,
            SourceChoice::Screen | SourceChoice::Synthetic | SourceChoice::Nothing => {
                ShareKind::Screen
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShareMode {
    #[default]
    Screen,
    Window,
    Test,
    Nothing,
}

impl ShareMode {
    pub const PICKER: [ShareMode; 3] = [ShareMode::Screen, ShareMode::Window, ShareMode::Nothing];

    pub fn source(self) -> SourceChoice {
        match self {
            ShareMode::Screen => SourceChoice::Screen,
            ShareMode::Window => SourceChoice::App,
            ShareMode::Test => SourceChoice::Synthetic,
            ShareMode::Nothing => SourceChoice::Nothing,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            ShareMode::Screen => t!("host-mode-screen"),
            ShareMode::Window => t!("host-mode-window"),
            ShareMode::Test => t!("host-font-test"),
            ShareMode::Nothing => t!("host-mode-voice-only"),
        }
    }

    pub(super) fn help(self) -> &'static str {
        match self {
            ShareMode::Screen => t!("host-screen-help"),
            ShareMode::Window => t!("host-window-help"),
            ShareMode::Test => t!("host-font-test-help"),
            ShareMode::Nothing => t!("host-voice-only-help"),
        }
    }

    pub(super) fn icon(self) -> Icon {
        match self {
            ShareMode::Screen => Icon::Monitor,
            ShareMode::Window => Icon::AppWindow,
            ShareMode::Test => Icon::Activity,
            ShareMode::Nothing => Icon::Mic,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetOption(pub CaptureTarget);

impl std::fmt::Display for TargetOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match &self.0 {
            CaptureTarget::Monitor { name, .. } => name,
            CaptureTarget::Window { title, .. } => title,
        };
        f.write_str(&ui::ellipsize(label, TARGET_LABEL_CHARS))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TargetLabel {
    pub(super) target: CaptureTarget,
    pub(super) chars: usize,
}

impl std::fmt::Display for TargetLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match &self.target {
            CaptureTarget::Monitor { name, .. } => name,
            CaptureTarget::Window { title, .. } => title,
        };
        f.write_str(&ui::ellipsize(label, self.chars))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pick<T> {
    pub value: T,
    pub label: String,
}

impl<T> std::fmt::Display for Pick<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub fn pick<T>(value: T, label: impl Into<String>) -> Pick<T> {
    Pick {
        value,
        label: label.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareOptions {
    pub source: SourceChoice,
    pub targets: Vec<CaptureTarget>,
    pub targets_error: Option<String>,
    pub apps: Result<Vec<PlayingApp>, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioRow {
    pub key: String,
    pub name: String,
    pub checked: bool,
    pub note: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadSlot(pub Option<u8>);

impl std::fmt::Display for PadSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str(t!("host-without-controller")),
            Some(slot) => write!(f, "{}", t!("host-slot-slot", slot = slot)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadMode(pub bool);

impl std::fmt::Display for PadMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0 {
            t!("host-as-is-which")
        } else {
            t!("host-converted-a-xbox-360")
        })
    }
}
