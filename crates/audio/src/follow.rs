use std::time::{Duration, Instant};

pub const SETTLE: Duration = Duration::from_millis(300);

pub const SETTLE_MAX: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Output,
    Input,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Console,
    Multimedia,
    Communications,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    DefaultChanged {
        flow: Flow,
        role: Role,
        device: Option<String>,
    },
    Invalidated,
}

#[derive(Debug, Clone)]
pub struct Follower {
    flow: Flow,
    device: Option<String>,
    pending: Option<(Instant, Instant)>,
}

impl Follower {
    pub fn new(flow: Flow, device: Option<String>) -> Self {
        Self {
            flow,
            device,
            pending: None,
        }
    }

    pub fn moves(&self, event: &DeviceEvent) -> bool {
        match event {
            DeviceEvent::DefaultChanged { flow, role, device } => {
                *flow == self.flow
                    && *role == Role::Console
                    && device.is_some()
                    && *device != self.device
            }
            DeviceEvent::Invalidated => true,
        }
    }

    pub fn note(&mut self, event: &DeviceEvent, now: Instant) {
        if self.moves(event) {
            let first = self.pending.map_or(now, |(first, _)| first);
            self.pending = Some((first, now));
        }
    }

    pub fn due(&self, now: Instant) -> bool {
        self.pending.is_some_and(|(first, last)| {
            now.saturating_duration_since(last) >= SETTLE
                || now.saturating_duration_since(first) >= SETTLE_MAX
        })
    }

    pub fn opened(&mut self, device: Option<String>) {
        self.device = device;
        self.pending = None;
    }
}

#[cfg(test)]
mod tests;
