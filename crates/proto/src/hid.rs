use std::fmt;

mod parse;

pub use parse::parse;

pub const MAX_DESCRIPTOR: usize = 4096;

pub const MAX_REPORT_BYTES: usize = 512;

pub const MAX_DECLARED_REPORT_BYTES: usize = 4096;

pub const MAX_PUSH: usize = 8;

pub const PAGE_GENERIC_DESKTOP: u16 = 0x01;
pub const PAGE_CONSUMER: u16 = 0x0C;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Application {
    pub page: u16,
    pub usage: u16,
}

impl Application {
    pub const fn is_controller(self) -> bool {
        self.page == PAGE_GENERIC_DESKTOP && matches!(self.usage, 0x04 | 0x05 | 0x08)
    }

    pub const fn is_keyboard_or_mouse(self) -> bool {
        (self.page == PAGE_GENERIC_DESKTOP
            && matches!(self.usage, 0x01 | 0x02 | 0x06 | 0x07 | 0x80))
            || (self.page == PAGE_CONSUMER && self.usage == 0x01)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HidSummary {
    pub applications: Vec<Application>,
    pub features: Vec<(u8, usize)>,
    pub max_input: usize,
    pub max_output: usize,
    pub outputs: Vec<(u8, usize)>,
    pub report_ids: bool,
}

impl HidSummary {
    pub fn has_controller(&self) -> bool {
        self.applications.iter().any(|app| app.is_controller())
    }

    pub fn has_keyboard_or_mouse(&self) -> bool {
        self.applications
            .iter()
            .any(|app| app.is_keyboard_or_mouse())
    }

    pub fn output_len(&self, id: u8) -> Option<usize> {
        self.outputs
            .iter()
            .find(|(output, _)| *output == id)
            .map(|(_, len)| len + usize::from(id == 0))
    }

    pub fn fit_output(&self, data: &[u8]) -> Vec<u8> {
        let Some(len) = data.first().and_then(|id| self.output_len(*id)) else {
            return data.to_vec();
        };
        let mut out = data[..data.len().min(len)].to_vec();
        out.resize(len, 0);
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HidError {
    Size(usize),
    Truncated,
    Stack,
    Collection,
    ReportTooLarge,
}

impl fmt::Display for HidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HidError::Size(len) => write!(
                f,
                "HID descriptor of {len} bytes (must be between 1 and {MAX_DESCRIPTOR})"
            ),
            HidError::Truncated => f.write_str("truncated HID descriptor"),
            HidError::Stack => f.write_str("HID descriptor with unbalanced Push and Pop"),
            HidError::Collection => f.write_str("HID descriptor with unbalanced collections"),
            HidError::ReportTooLarge => write!(
                f,
                "HID descriptor with a report larger than {MAX_DECLARED_REPORT_BYTES} bytes"
            ),
        }
    }
}

impl std::error::Error for HidError {}
