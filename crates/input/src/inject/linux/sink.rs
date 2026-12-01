use super::*;

pub struct LinuxSink {
    pub(super) ei: EiBackend,
    pub(super) pads: BTreeMap<u8, VirtualPad>,
    pub(super) raw: BTreeMap<u8, RawPad>,
    pub(super) xinput: BTreeSet<u8>,
    pub(super) rumble_stops: Vec<(u8, Rumble)>,
    pub(super) pressed: PressedKeys,
    pub(super) pad_state: PadTracker,
    pub(super) kbm_scratch: Vec<InputEvent>,
    pub(super) text_scratch: Vec<Typing>,
    pub(super) evdev_scratch: Vec<evdev::InputEvent>,
}

impl LinuxSink {
    pub fn new(eis: Option<EisProvider>) -> Self {
        Self {
            ei: EiBackend::Idle(eis),
            pads: BTreeMap::new(),
            raw: BTreeMap::new(),
            xinput: BTreeSet::new(),
            rumble_stops: Vec::new(),
            pressed: PressedKeys::default(),
            pad_state: PadTracker::default(),
            kbm_scratch: Vec::with_capacity(64),
            text_scratch: Vec::new(),
            evdev_scratch: Vec::with_capacity(32),
        }
    }

    pub(super) fn kbm_batch(
        &mut self,
        run: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        self.kbm_scratch.clear();
        self.text_scratch.clear();
        let ei = if run
            .iter()
            .any(|event| matches!(event, InputEvent::Text { .. }))
        {
            match self.ei.ready() {
                Ok(ei) => Some(ei),
                Err(err) => {
                    errors.push(err);
                    return 0;
                }
            }
        } else {
            None
        };
        for event in run {
            let write = match *event {
                InputEvent::Key { code, pressed } => self.pressed.key(guest, code, pressed),
                InputEvent::MouseButton { button, pressed } => {
                    self.pressed.button(guest, button, pressed)
                }
                InputEvent::Text { ch } => {
                    let pressed = &self.pressed;
                    match ei.and_then(|ei| ei.text_typing(ch, |code| pressed.is_held(code))) {
                        Some(stroke) => {
                            self.text_scratch.push(stroke);
                            true
                        }
                        None => false,
                    }
                }
                _ => true,
            };
            if write {
                self.kbm_scratch.push(*event);
            }
        }
        if self.kbm_scratch.is_empty() {
            return run.len();
        }
        let (scratch, strokes) = (&self.kbm_scratch, &self.text_scratch);
        match self
            .ei
            .ready()
            .and_then(|ei| ei.inject_many(scratch, strokes))
        {
            Ok(()) => run.len(),
            Err(err) => {
                for event in self.kbm_scratch.iter().rev() {
                    match *event {
                        InputEvent::Key { code, pressed } => {
                            self.pressed.key(guest, code, !pressed);
                        }
                        InputEvent::MouseButton { button, pressed } => {
                            self.pressed.button(guest, button, !pressed);
                        }
                        _ => {}
                    }
                }
                errors.push(err);
                0
            }
        }
    }

    pub(super) fn retire(&mut self, slot: u8, pad: Option<VirtualPad>) {
        if pad.is_some_and(|pad| pad.rumble.reported().is_on()) {
            self.rumble_stops.push((slot, Rumble::OFF));
        }
    }

    pub(super) fn pad_batch(
        &mut self,
        slot: u8,
        run: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        if self.raw.contains_key(&slot) {
            return run.len();
        }
        let Self {
            pads,
            pad_state,
            evdev_scratch,
            ..
        } = self;
        let Some(pad) = pads.get_mut(&slot) else {
            errors.push(InputError::NoSuchSlot(slot));
            return 0;
        };
        evdev_scratch.clear();
        for event in run {
            match event {
                InputEvent::GamepadButton { .. } | InputEvent::GamepadAxis { .. } => {
                    pad.queue(event, evdev_scratch);
                }
                InputEvent::GamepadDisconnected { .. } => {
                    for neutral in pad_state.neutral_events(None, Some(slot)) {
                        pad.queue(&neutral, evdev_scratch);
                    }
                }
                _ => {}
            }
        }
        if let Err(err) = pad.flush(evdev_scratch) {
            errors.push(err);
            return 0;
        }
        for event in run {
            if matches!(
                event,
                InputEvent::GamepadButton { .. } | InputEvent::GamepadAxis { .. }
            ) {
                pad_state.note(guest, event);
            }
        }
        run.len()
    }
}
