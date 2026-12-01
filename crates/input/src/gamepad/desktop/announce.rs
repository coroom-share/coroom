use super::*;

impl Worker<'_> {
    pub(super) fn reannounce(&mut self) {
        let shared = self.shared;
        let link = &shared.link;
        let generation = shared.generation.load(Ordering::Acquire);
        if self.repick || generation != self.seen_generation {
            self.repick = false;
            self.seen_generation = generation;
            let choice = shared.choice.lock().unwrap_or_else(PoisonError::into_inner);
            self.active = pick(&choice, &self.connected, self.active);
        }
        let slot = shared.slot.load(Ordering::Acquire);
        let wanted = self.active.filter(|_| slot != 0).map(|id| (slot, id));
        if wanted == self.announced {
            return;
        }
        let connected = &self.connected;
        let key_at = |id: Option<Source>| {
            id.and_then(|id| connected.iter().find(|(c, ..)| *c == id))
                .map(|(_, key, _)| format!("{} {:04x}:{:04x}", key.name, key.vendor, key.product))
        };
        crate::hid_trace!(
            old = ?self.announced,
            old_pad = ?key_at(self.announced.map(|(_, id)| id)),
            new = ?wanted,
            new_pad = ?key_at(wanted.map(|(_, id)| id)),
            revive = self.revive,
            raw_deaths = self.raw_deaths,
            choice = ?*shared.choice.lock().unwrap_or_else(PoisonError::into_inner),
            connected = ?connected.iter().map(|(id, key, _)| format!("{id:?} {} {:04x}:{:04x}", key.name, key.vendor, key.product)).collect::<Vec<_>>(),
            "the gamepad announced to the host changes (it is opened raw again)"
        );
        if !std::mem::take(&mut self.revive) {
            self.raw_deaths = 0;
        }
        if let Some((old, old_id)) = self.announced {
            link.event(InputEvent::GamepadDisconnected { slot: old });
            if std::mem::take(&mut self.unplugged) {
                link.unplugged(old);
            }
            if let (Some(mut state), Source::Gilrs(old_id)) = (self.rumble.take(), old_id) {
                self.motors
                    .deliver(&mut state, &mut self.gilrs, old_id, Rumble::OFF);
            }
            self.motors = SlotMotors::new();
        }
        self.raw = None;
        self.axes.reset();
        let key = wanted.and_then(|(_, id)| self.connected.iter().find(|(c, ..)| *c == id));
        if let (Some((slot, id)), Some((_, key, _))) = (wanted, key) {
            link.event(InputEvent::GamepadConnected {
                slot,
                kind: GamepadKind::Xbox,
            });
            self.raw = Some(if self.raw_deaths > RAW_RETRIES {
                warn!(name = %key.name, "{RAW_DIED}: it goes converted until it is reconnected");
                declare_converted(link, slot, key, PadNote::RawBroke)
            } else {
                declare(
                    link,
                    slot,
                    key,
                    &shared.paused,
                    matches!(id, Source::Direct(_)),
                )
            });
            self.last_declared = Instant::now();
            self.rumble = Some(PadRumble::new(&key.name, rumble_help()));
        }
        self.announced = wanted;
        self.publish = true;
    }

    pub(super) fn periodic(&mut self, axes_due: Instant) {
        let link = &self.shared.link;
        let now = Instant::now();
        if let (Some((slot, _)), Some(pad)) = (self.announced, self.raw.as_ref())
            && now.saturating_duration_since(self.last_declared) >= DECLARE_RETRY
            && !link.answered(slot)
        {
            self.last_declared = now;
            let declared = pad
                .declared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(declared) = declared {
                debug!(
                    slot,
                    "the host did not answer the gamepad declaration: it is repeated"
                );
                link.pad(declared);
            }
        }
        if let (Some((slot, _)), Some(outputs)) = (
            self.announced,
            self.raw.as_mut().and_then(|raw| raw.outputs.as_mut()),
        ) && now.saturating_duration_since(self.last_outputs) >= IDLE_POLL
        {
            self.last_outputs = now;
            outputs.deliver(slot, link.outputs());
        }
        if let (Some((slot, Source::Gilrs(id))), Some(state)) =
            (self.announced, self.rumble.as_mut())
            && now.saturating_duration_since(self.last_rumble) >= IDLE_POLL
        {
            self.last_rumble = now;
            let wanted = slot_rumble(link.as_ref(), slot, self.raw.as_ref());
            self.motors.deliver(state, &mut self.gilrs, id, wanted);
        }
        if self.axes.has_pending() && now >= axes_due {
            self.last_axes = Some(now);
            match self.announced {
                Some((slot, _)) => self.axes.drain_changed(|axis, value, at| {
                    link.event_at(InputEvent::GamepadAxis { slot, axis, value }, at);
                }),
                None => self.axes.reset(),
            }
        }
    }
}
