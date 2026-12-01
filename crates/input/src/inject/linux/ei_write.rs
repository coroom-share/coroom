use super::*;

impl EiInput {
    pub(super) fn target<'s>(
        state: &'s EiState,
        area: &PointerArea,
        event: &InputEvent,
    ) -> Result<Option<&'s EiDevice>, InputError> {
        let capability = match *event {
            InputEvent::Key { .. } | InputEvent::Text { .. } => DeviceCapability::Keyboard,
            InputEvent::MouseButton { .. } => DeviceCapability::Button,
            InputEvent::MouseMove { .. } => DeviceCapability::Pointer,
            InputEvent::MouseMoveAbsolute { .. } => match area {
                PointerArea::Window { .. } => DeviceCapability::Pointer,
                _ => DeviceCapability::PointerAbsolute,
            },
            InputEvent::Wheel { .. } => DeviceCapability::Scroll,
            InputEvent::GamepadConnected { .. }
            | InputEvent::GamepadDisconnected { .. }
            | InputEvent::GamepadButton { .. }
            | InputEvent::GamepadAxis { .. }
            | InputEvent::ReleaseAll => return Ok(None),
        };
        Self::device(state, capability).map(Some).ok_or_else(|| {
            InputError::NotReady(format!(
                "the compositor offers no active EI device with {capability:?}"
            ))
        })
    }

    pub(super) fn device(state: &EiState, capability: DeviceCapability) -> Option<&EiDevice> {
        state
            .devices
            .iter()
            .find(|device| device.resumed && device.device.has_capability(capability))
    }

    pub(super) fn text_typing(&self, ch: char, held: impl Fn(u16) -> bool) -> Option<Typing> {
        let state = lock(&self.state);
        let Some(keyboard) = Self::device(&state, DeviceCapability::Keyboard) else {
            debug!(?ch, "EI: no active keyboard; the text is dropped");
            return None;
        };
        let Some(keymap) = &keyboard.text else {
            debug!(
                ?ch,
                "EI: the keyboard announces no XKB keymap; the text is dropped"
            );
            return None;
        };
        let typing = keymap.lookup(ch, keyboard.keyboard, held);
        if typing.is_none() {
            debug!(
                ?ch,
                state = ?keyboard.keyboard,
                "EI: the character cannot be typed in the active layout with what is held; \
                 it is dropped"
            );
        }
        typing
    }

    pub(super) fn type_text(device: &reis::event::Device, typing: &Typing, serial: u32, time: u64) {
        let Some(keyboard) = device.interface::<ei::Keyboard>() else {
            return;
        };
        for (index, stroke) in typing.strokes().iter().enumerate() {
            if index > 0 {
                device.device().frame(serial, time);
            }
            for modifier in stroke.modifiers() {
                keyboard.key(u32::from(modifier), ei::keyboard::KeyState::Press);
            }
            keyboard.key(u32::from(stroke.key), ei::keyboard::KeyState::Press);
            device.device().frame(serial, time);
            keyboard.key(u32::from(stroke.key), ei::keyboard::KeyState::Released);
            for modifier in stroke.modifiers().rev() {
                keyboard.key(u32::from(modifier), ei::keyboard::KeyState::Released);
            }
        }
    }
}
