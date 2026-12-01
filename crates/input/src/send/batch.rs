use super::*;

#[derive(Debug, Default)]
pub(super) struct Batch {
    pub(super) events: Vec<InputEvent>,
    pub(super) pads: Vec<PadData>,
    pub(super) pad_bytes: usize,
    pub(super) first: Option<Instant>,
    pub(super) urgent: bool,
    pub(super) reserved: usize,
}

impl Batch {
    pub(super) fn is_empty(&self) -> bool {
        self.events.is_empty() && self.pads.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.events.clear();
        self.pads.clear();
        self.pad_bytes = 0;
        self.first = None;
        self.urgent = false;
    }

    pub(super) fn pads_full(&self, len: usize) -> bool {
        self.pads.len() >= MAX_PADS || self.pad_bytes + len > MAX_PAD_DATAGRAM_BYTES
    }

    pub(super) fn events_full(&self) -> bool {
        self.events.len() + self.reserved >= MAX_EVENTS
    }

    pub(super) fn push_pad(&mut self, pad: PadData, at: Instant) {
        self.first.get_or_insert(at);
        if let PadData::Report { data, .. } = &pad {
            self.pad_bytes += data.len();
        }
        self.pads.push(pad);
    }

    pub(super) fn push(&mut self, event: InputEvent, at: Instant, stats: &SenderStats) -> bool {
        match event {
            InputEvent::MouseMoveAbsolute { .. } => {
                if let Some(last) = self
                    .events
                    .iter_mut()
                    .rev()
                    .find(|e| matches!(e, InputEvent::MouseMoveAbsolute { .. }))
                {
                    self.first.get_or_insert(at);
                    *last = event;
                    return true;
                }
            }
            InputEvent::GamepadAxis { slot, axis, .. } => {
                if let Some(last) = self.events.iter_mut().rev().find(|e| {
                    matches!(e, InputEvent::GamepadAxis { slot: s, axis: a, .. } if *s == slot && *a == axis)
                }) {
                    self.first.get_or_insert(at);
                    *last = event;
                    return true;
                }
            }
            InputEvent::MouseMove { dx, dy } if self.events_full() => {
                if let Some(InputEvent::MouseMove { dx: ldx, dy: ldy }) = self
                    .events
                    .iter_mut()
                    .rev()
                    .find(|e| matches!(e, InputEvent::MouseMove { .. }))
                {
                    *ldx = ldx.saturating_add(dx);
                    *ldy = ldy.saturating_add(dy);
                    stats.merged.fetch_add(1, Ordering::Relaxed);
                    return true;
                }
            }
            _ => {}
        }
        if self.events_full() {
            return false;
        }
        self.first.get_or_insert(at);
        self.urgent |= !event.is_continuous();
        self.events.push(event);
        true
    }
}
