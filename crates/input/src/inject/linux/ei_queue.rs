use super::*;

impl EiInput {
    pub(super) fn queue(&self, device: &reis::event::Device, event: &InputEvent) {
        match *event {
            InputEvent::Key { code, pressed } => {
                if let Some(keyboard) = device.interface::<ei::Keyboard>() {
                    let state = if pressed {
                        ei::keyboard::KeyState::Press
                    } else {
                        ei::keyboard::KeyState::Released
                    };
                    keyboard.key(u32::from(code), state);
                }
            }
            InputEvent::MouseButton { button, pressed } => {
                let code = match button {
                    MouseButton::Left => codes::BTN_LEFT,
                    MouseButton::Right => codes::BTN_RIGHT,
                    MouseButton::Middle => codes::BTN_MIDDLE,
                    MouseButton::Back => codes::BTN_SIDE,
                    MouseButton::Forward => codes::BTN_EXTRA,
                };
                if let Some(buttons) = device.interface::<ei::Button>() {
                    let state = if pressed {
                        ei::button::ButtonState::Press
                    } else {
                        ei::button::ButtonState::Released
                    };
                    buttons.button(u32::from(code), state);
                }
            }
            InputEvent::MouseMove { dx, dy } => Self::motion(device, dx, dy),
            InputEvent::MouseMoveAbsolute { x, y } => {
                if let PointerArea::Window { width, height } = &self.area {
                    let host = *lock(&self.host_cursor);
                    let delta =
                        lock(&self.window).motion((x, y), (*width, *height), host, Instant::now());
                    if let Some((dx, dy)) = delta {
                        Self::motion(device, dx, dy);
                    }
                } else {
                    self.absolute(device, x, y);
                }
            }
            InputEvent::Wheel { dx, dy } => {
                if let Some(scroll) = device.interface::<ei::Scroll>() {
                    scroll.scroll_discrete(dx, dy.saturating_neg());
                }
            }
            InputEvent::Text { .. }
            | InputEvent::GamepadConnected { .. }
            | InputEvent::GamepadDisconnected { .. }
            | InputEvent::GamepadButton { .. }
            | InputEvent::GamepadAxis { .. }
            | InputEvent::ReleaseAll => {}
        }
    }

    pub(super) fn motion(device: &reis::event::Device, dx: i32, dy: i32) {
        if let Some(pointer) = device.interface::<ei::Pointer>() {
            pointer.motion_relative(dx as f32, dy as f32);
        }
    }

    pub(super) fn with_relative(
        &self,
        state: &EiState,
        events: &[InputEvent],
    ) -> Option<Vec<InputEvent>> {
        if matches!(self.area, PointerArea::Window { .. })
            || !events
                .iter()
                .any(|event| matches!(event, InputEvent::MouseMoveAbsolute { .. }))
        {
            return None;
        }
        Self::device(state, DeviceCapability::Pointer)?;
        let absolute = Self::device(state, DeviceCapability::PointerAbsolute)?;
        let mut last = lock(&self.last_point);
        let mut out = Vec::with_capacity(events.len() + 1);
        for event in events {
            if let InputEvent::MouseMoveAbsolute { x, y } = *event
                && let Some(point) = self.absolute_point(&absolute.device, x, y)
            {
                if let Some(delta) = relative_step(&mut last, point) {
                    out.push(InputEvent::MouseMove {
                        dx: delta.0,
                        dy: delta.1,
                    });
                } else {
                    *last = Some(point);
                }
            }
            out.push(*event);
        }
        Some(out)
    }

    pub(super) fn absolute(&self, device: &reis::event::Device, x: u16, y: u16) {
        let Some(pointer) = device.interface::<ei::PointerAbsolute>() else {
            return;
        };
        if let Some((px, py)) = self.absolute_point(device, x, y) {
            pointer.motion_absolute(px as f32, py as f32);
        }
    }

    pub(super) fn absolute_point(
        &self,
        device: &reis::event::Device,
        x: u16,
        y: u16,
    ) -> Option<(f64, f64)> {
        device.interface::<ei::PointerAbsolute>()?;
        let regions = device.regions();
        let region = monitor_region(regions, &self.area);
        if region.is_none_or(|(_, exact)| !exact) && regions.len() > 1 {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                tracing::warn!(
                    area = ?self.area,
                    regions = regions.len(),
                    "EI: no region matches the shared monitor; the first one is used"
                );
            });
        }
        let (ox, oy, w, h) = region
            .map(|(region, _)| (region.x, region.y, region.width, region.height))
            .or_else(|| device.dimensions().map(|(w, h)| (0, 0, w, h)))
            .unwrap_or((0, 0, 1920, 1080));
        let scale = |value: u16, size: u32| {
            f64::from(value) / f64::from(u16::MAX) * f64::from(size.saturating_sub(1))
        };
        Some((f64::from(ox) + scale(x, w), f64::from(oy) + scale(y, h)))
    }
}
