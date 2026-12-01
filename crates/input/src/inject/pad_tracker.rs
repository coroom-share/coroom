use super::*;

#[derive(Debug, Default)]
pub struct PadTracker {
    pads: BTreeMap<u8, PadState>,
}

#[derive(Debug, Default)]
pub(super) struct PadState {
    owner: Option<GuestId>,
    buttons: BTreeSet<GamepadButton>,
    axes: BTreeMap<GamepadAxis, i16>,
}

impl PadTracker {
    pub fn note(&mut self, guest: GuestId, event: &InputEvent) {
        let (slot, pad) = match event {
            InputEvent::GamepadButton { slot, .. }
            | InputEvent::GamepadAxis { slot, .. }
            | InputEvent::GamepadConnected { slot, .. }
            | InputEvent::GamepadDisconnected { slot } => {
                (*slot, self.pads.entry(*slot).or_default())
            }
            _ => return,
        };
        let _ = slot;
        pad.owner = Some(guest);
        match event {
            InputEvent::GamepadButton {
                button, pressed, ..
            } => {
                if *pressed {
                    pad.buttons.insert(*button);
                } else {
                    pad.buttons.remove(button);
                }
            }
            InputEvent::GamepadAxis { axis, value, .. } => {
                if *value == 0 {
                    pad.axes.remove(axis);
                } else {
                    pad.axes.insert(*axis, *value);
                }
            }
            _ => {}
        }
    }

    pub fn neutral_events(&mut self, guest: Option<GuestId>, slot: Option<u8>) -> Vec<InputEvent> {
        let mut out = Vec::new();
        for (pad_slot, pad) in &mut self.pads {
            let matches = guest.is_none_or(|guest| pad.owner == Some(guest))
                && slot.is_none_or(|slot| slot == *pad_slot);
            if !matches {
                continue;
            }
            for button in std::mem::take(&mut pad.buttons) {
                out.push(InputEvent::GamepadButton {
                    slot: *pad_slot,
                    button,
                    pressed: false,
                });
            }
            for axis in std::mem::take(&mut pad.axes).into_keys() {
                out.push(InputEvent::GamepadAxis {
                    slot: *pad_slot,
                    axis,
                    value: 0,
                });
            }
        }
        out
    }

    pub fn forget(&mut self, slot: u8) {
        self.pads.remove(&slot);
    }
}
