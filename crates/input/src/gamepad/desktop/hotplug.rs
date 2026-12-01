use super::*;

impl Worker<'_> {
    pub(super) fn note_event(&mut self, event: &gilrs::Event) {
        if matches!(
            event.event,
            EventType::ButtonPressed(..)
                | EventType::ButtonReleased(..)
                | EventType::ButtonChanged(..)
                | EventType::AxisChanged(..)
        ) {
            self.hear(Source::Gilrs(event.id));
        }
        match event.event {
            EventType::Connected => {
                let key = key_of(&self.gilrs, event.id);
                info!(
                    id = ?event.id,
                    name = %key.name,
                    vendor = format_args!("{:04x}", key.vendor),
                    product = format_args!("{:04x}", key.product),
                    "gamepad connected"
                );
                let looks = looks_of(&self.gilrs, event.id);
                self.unplugged |= self
                    .announced
                    .is_some_and(|(_, id)| id == Source::Gilrs(event.id));
                self.listed.retain(|(id, ..)| *id != event.id);
                self.listed.push((event.id, key, looks));
                self.rescan = true;
            }
            EventType::ButtonPressed(..) => {
                if let Some((_, key, _)) = self.listed.iter().find(|(id, ..)| *id == event.id) {
                    let mut pressed = self
                        .shared
                        .pressed
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    *pressed = (pressed.0.wrapping_add(1), Some(key.clone()));
                }
            }
            EventType::Disconnected => {
                let gone = self.listed.iter().find(|(id, ..)| *id == event.id);
                info!(
                    id = ?event.id,
                    name = ?gone.map(|(_, key, _)| &key.name),
                    vendor = ?gone.map(|(_, key, _)| format!("{:04x}", key.vendor)),
                    product = ?gone.map(|(_, key, _)| format!("{:04x}", key.product)),
                    announced = self.announced.is_some_and(|(_, id)| id == Source::Gilrs(event.id)),
                    "gamepad disconnected"
                );
                self.unplugged |= self
                    .announced
                    .is_some_and(|(_, id)| id == Source::Gilrs(event.id));
                self.listed.retain(|(id, ..)| *id != event.id);
                self.heard
                    .retain(|(source, _)| *source != Source::Gilrs(event.id));
                self.rescan = true;
            }
            _ => {}
        }
    }

    #[cfg(any(
        all(target_os = "linux", feature = "linux-portal"),
        target_os = "windows"
    ))]
    pub(super) fn trace_hid(&mut self) {
        if !crate::hidtrace::enabled() || self.last_scan.elapsed() < HID_SCAN {
            return;
        }
        self.last_scan = Instant::now();
        let now: HidSeen = platform::snapshot().into_iter().collect();
        if let Some(before) = &self.hid_seen {
            for (vendor, product, path) in now.difference(before) {
                crate::hid_trace!(
                    vendor = format_args!("{vendor:04x}"),
                    product = format_args!("{product:04x}"),
                    path,
                    "gamepad HID collection: arrived"
                );
            }
            for (vendor, product, path) in before.difference(&now) {
                crate::hid_trace!(
                    vendor = format_args!("{vendor:04x}"),
                    product = format_args!("{product:04x}"),
                    path,
                    "gamepad HID collection: left"
                );
            }
        } else {
            for (vendor, product, path) in &now {
                crate::hid_trace!(
                    vendor = format_args!("{vendor:04x}"),
                    product = format_args!("{product:04x}"),
                    path,
                    "gamepad HID collection: present at start"
                );
            }
        }
        self.hid_seen = Some(now);
    }

    pub(super) fn apply_pause(&mut self) {
        let shared = self.shared;
        let polled = self
            .raw
            .as_ref()
            .and_then(|raw| raw.xinput.as_ref())
            .is_some_and(XShared::reading);
        let pause = rests(
            shared.paused.load(Ordering::Acquire),
            shared.focused.load(Ordering::Acquire),
            NEEDS_FOCUS,
            matches!(self.announced, Some((_, Source::Gilrs(_)))) && !polled,
        );
        if pause == self.paused {
            return;
        }
        self.paused = pause;
        self.axes.reset();
        let link = &self.shared.link;
        if let Some((slot, id)) = self.announced
            && !polled
            && !self.raw.as_ref().is_some_and(|r| r.hid && link.raw(slot))
        {
            let now = match id {
                _ if self.paused => Some(None),
                Source::Gilrs(id) => Some(Some(held(&self.gilrs, id))),
                Source::Direct(_) => None,
            };
            for event in now.into_iter().flat_map(|held| pause_events(slot, held)) {
                link.event(event);
            }
        }
    }

    pub(super) fn publish_pads(&mut self) {
        if !self.publish {
            return;
        }
        self.publish = false;
        let active = self.announced.map(|(_, id)| id);
        let kinds = &mut self.kinds;
        let list: Vec<ConnectedPad> = self
            .connected
            .iter()
            .map(|(id, key, looks)| ConnectedPad {
                key: key.clone(),
                looks: *looks,
                kind: kinds
                    .entry(key.clone())
                    .or_insert_with(|| kind_of(key))
                    .clone(),
                active: Some(*id) == active,
            })
            .collect();
        let seen: Vec<SeenPad> = self
            .assessed
            .iter()
            .flatten()
            .map(|seen| SeenPad {
                state: match seen.pad.state {
                    _ if Some(self.source(seen.origin)) == active => SeenState::Active,
                    state => state,
                },
                last_input: self.heard_at(self.source(seen.origin)),
                ..seen.pad.clone()
            })
            .collect();
        let shared = self.shared;
        *shared.pads.lock().unwrap_or_else(PoisonError::into_inner) = list;
        *shared.seen.lock().unwrap_or_else(PoisonError::into_inner) = seen;
    }
}
