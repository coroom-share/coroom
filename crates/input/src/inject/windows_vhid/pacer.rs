use super::*;

pub trait VhidDevice: Send + 'static {
    fn create(&mut self, pad: u8, spec: &PadSpec) -> Result<(), InputError>;
    fn destroy(&mut self, pad: u8) -> Result<(), InputError>;
    fn input(&mut self, pad: u8, report: &[u8]) -> Result<(), InputError>;
    fn take_output(&mut self) -> Result<Option<DriverOutput>, InputError>;
    fn xusb_slots(&self) -> Vec<u8>;
    fn xusb_activate(&mut self, slot: u8, vendor: u16, product: u16) -> Result<(), InputError>;
    fn xusb_deactivate(&mut self, slot: u8) -> Result<(), InputError>;
    fn xusb_state(&mut self, slot: u8, state: &XusbState) -> Result<(), InputError>;
    fn xusb_rumble(&mut self, slot: u8) -> Result<XusbRumble, InputError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Xusb(u8),
    Hid(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    Hid([u8; REPORT_LEN]),
    Xusb([u8; size::XUSB_STATE]),
}

impl Wire {
    pub(super) fn digital(&self) -> &[u8] {
        match self {
            Wire::Hid(bytes) => &bytes[offset::BUTTONS..offset::BUTTONS + 2],
            Wire::Xusb(bytes) => &bytes[0..2],
        }
    }

    pub(super) fn hat(&self) -> Option<u8> {
        match self {
            Wire::Hid(bytes) => Some(bytes[offset::HAT]),
            Wire::Xusb(_) => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ReportPacer {
    pub(super) sent: Option<Wire>,
    pub(super) sent_at: Option<Instant>,
    pub(super) pending: Option<Wire>,
}

impl ReportPacer {
    pub fn offer(&mut self, report: Wire, now: Instant) -> Option<Wire> {
        if self.sent == Some(report) {
            self.pending = None;
            return None;
        }
        let urgent = self.sent.is_none_or(|sent| {
            sent.digital() != report.digital()
                || sent.hat() != report.hat()
                || std::mem::discriminant(&sent) != std::mem::discriminant(&report)
        });
        let due = self
            .sent_at
            .is_none_or(|at| now.saturating_duration_since(at) >= REPORT_INTERVAL);
        if urgent || due {
            self.pending = None;
            Some(report)
        } else {
            self.pending = Some(report);
            None
        }
    }

    pub fn sent(&mut self, report: Wire, now: Instant) {
        self.sent = Some(report);
        self.sent_at = Some(now);
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending?;
        Some(
            self.sent_at
                .map_or_else(Instant::now, |at| at + REPORT_INTERVAL),
        )
    }

    pub fn take_due(&mut self, now: Instant) -> Option<Wire> {
        if self.deadline().is_some_and(|deadline| deadline <= now) {
            self.pending.take()
        } else {
            None
        }
    }

    pub fn keepalive_deadline(&self, keepalive: Duration) -> Option<Instant> {
        if self.pending.is_some() {
            return None;
        }
        self.sent?;
        self.sent_at.map(|at| at + keepalive)
    }

    pub fn take_keepalive(&self, now: Instant, keepalive: Duration) -> Option<Wire> {
        if self
            .keepalive_deadline(keepalive)
            .is_some_and(|deadline| deadline <= now)
        {
            self.sent
        } else {
            None
        }
    }
}
