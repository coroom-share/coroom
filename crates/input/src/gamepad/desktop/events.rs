use super::*;

impl Worker<'_> {
    pub(super) fn drain_events(&mut self, timeout: Duration) {
        let shared = self.shared;
        let link = &shared.link;
        let mut next = self.gilrs.next_event_blocking(Some(timeout));
        while let Some(event) = next {
            self.note_event(&event);
            next = self.gilrs.next_event();
            let Some((slot, announced_id)) = self.announced else {
                continue;
            };
            if Source::Gilrs(event.id) == announced_id
                && let Some(xinput) = self.raw.as_ref().and_then(|raw| raw.xinput.as_ref())
            {
                xinput.moved.fetch_add(1, Ordering::AcqRel);
                if xinput.reading() {
                    continue;
                }
            }
            if self.paused
                || Source::Gilrs(event.id) != announced_id
                || self.raw.as_ref().is_some_and(|r| r.hid && link.raw(slot))
            {
                continue;
            }
            let at = instant_of(event.time);
            match event.event {
                EventType::ButtonPressed(pressed, _) => {
                    if let Some(button) = button(pressed) {
                        link.event_at(
                            InputEvent::GamepadButton {
                                slot,
                                button,
                                pressed: true,
                            },
                            at,
                        );
                    }
                }
                EventType::ButtonReleased(released, _) => {
                    if let Some(button) = button(released) {
                        link.event_at(
                            InputEvent::GamepadButton {
                                slot,
                                button,
                                pressed: false,
                            },
                            at,
                        );
                    }
                }
                EventType::ButtonChanged(Button::LeftTrigger2, value, _) => {
                    self.axes
                        .set_at(GamepadAxis::LeftTrigger, trigger_value(value), at);
                }
                EventType::ButtonChanged(Button::RightTrigger2, value, _) => {
                    self.axes
                        .set_at(GamepadAxis::RightTrigger, trigger_value(value), at);
                }
                EventType::AxisChanged(changed, value, _) => {
                    if let Some(axis) = axis(changed) {
                        self.axes.set_at(axis, stick_value(value), at);
                    }
                }
                _ => {}
            }
        }
    }
}
