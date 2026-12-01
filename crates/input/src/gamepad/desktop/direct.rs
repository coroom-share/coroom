use super::*;
use crate::gamepad::hear;

pub(super) const HEARD_REFRESH: Duration = Duration::from_millis(250);

pub(super) fn controllers(previous: &[HidController]) -> Vec<HidController> {
    #[cfg(target_os = "windows")]
    {
        platform::controllers(previous)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = previous;
        Vec::new()
    }
}

fn log_seen(assessed: &[Assessed]) {
    if assessed.is_empty() {
        info!(
            "no controller seen: the system gamepad API lists none and there is no HID gamepad \
             collection"
        );
    }
    for seen in assessed {
        let pad = &seen.pad;
        let reason = match pad.state {
            SeenState::Rejected(reason) => reason.to_string(),
            SeenState::Active | SeenState::Ready => String::new(),
        };
        info!(
            name = %pad.key.name,
            vendor = format_args!("{:04x}", pad.key.vendor),
            product = format_args!("{:04x}", pad.key.product),
            bus = ?pad.bus,
            source = ?pad.source,
            accepted = reason.is_empty(),
            reason = %reason,
            "controller seen"
        );
    }
}

impl Worker<'_> {
    pub(super) fn hear(&mut self, source: Source) {
        self.publish |= hear(&mut self.heard, source, Instant::now(), HEARD_REFRESH);
    }

    pub(super) fn heard_at(&self, source: Source) -> Option<Instant> {
        self.heard
            .iter()
            .find(|(heard, _)| *heard == source)
            .map(|(_, at)| *at)
    }

    pub(super) fn source(&self, origin: Origin) -> Source {
        match origin {
            Origin::Listed(index) => Source::Gilrs(self.listed[index].0),
            Origin::Direct(id) => Source::Direct(id),
        }
    }

    pub(super) fn scan(&mut self) {
        let asked = self.shared.rescan.load(Ordering::Acquire);
        let forced = asked != self.seen_rescan;
        let idle = self.announced.is_none() && self.scanned.elapsed() >= HID_SCAN;
        if !(self.rescan || forced || idle) {
            return;
        }
        self.rescan = false;
        self.seen_rescan = asked;
        self.scanned = Instant::now();
        self.hid = controllers(if forced { &[] } else { &self.hid });
        let listed: Vec<(PadKey, PadLooks)> = self
            .listed
            .iter()
            .map(|(_, key, looks)| (key.clone(), *looks))
            .collect();
        let assessed = assess(&self.hid, &listed);
        let connected: Vec<Connected> = assessed
            .iter()
            .filter(|seen| seen.usable())
            .map(|seen| {
                let looks = match seen.origin {
                    Origin::Listed(index) => listed[index].1,
                    Origin::Direct(_) => PadLooks::Gamepad,
                };
                (self.source(seen.origin), seen.pad.key.clone(), looks)
            })
            .collect();
        if forced || self.assessed.as_ref() != Some(&assessed) {
            log_seen(&assessed);
            self.publish = true;
        }
        if connected != self.connected {
            self.connected = connected;
            self.publish = true;
            self.repick = true;
        }
        self.assessed = Some(assessed);
    }
}
