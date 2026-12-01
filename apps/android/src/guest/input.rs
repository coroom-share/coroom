use super::*;

impl Guest {
    pub fn set_video_paused(&self, paused: bool) -> Result<(), Failure> {
        lock(&self.session)
            .as_ref()
            .ok_or_else(|| Failure::unknown("you are no longer in the room"))?
            .set_video_paused(paused)?;
        if self.video_off.swap(paused, Ordering::AcqRel) != paused && paused {
            let _ = lock(&self.touch).reset();
            let _ = lock(&self.mouse).release();
        }
        Ok(())
    }

    pub fn video_paused(&self) -> bool {
        self.video_off.load(Ordering::Acquire)
    }

    pub fn touch(
        &self,
        action_masked: i32,
        action_pointer_id: i32,
        pointers: &[TouchPointer],
        time_ms: u64,
    ) -> Option<u64> {
        if self.video_paused() {
            return None;
        }
        let action = TouchAction::from_android(action_masked, action_pointer_id)?;
        let mut touch = lock(&self.touch);
        for event in touch.on_touch(action, pointers, time_ms) {
            self.input.send(event);
        }
        touch.next_deadline()
    }

    pub fn touch_tick(&self, time_ms: u64) -> Option<u64> {
        let mut touch = lock(&self.touch);
        for event in touch.tick(time_ms) {
            self.input.send(event);
        }
        touch.next_deadline()
    }

    pub fn set_touch_mode(&self, mode: TouchMode) {
        for event in lock(&self.touch).set_mode(mode) {
            self.input.send(event);
        }
    }

    pub fn set_touch_config(&self, config: TouchConfig) {
        lock(&self.touch).set_config(config);
    }

    pub fn set_view(&self, width: u32, height: u32) {
        lock(&self.touch).set_view(width, height);
    }

    pub fn key(&self, keycode: i32, scancode: i32, pressed: bool) -> bool {
        if self.video_paused() {
            return false;
        }
        let Some(code) = evdev_from_android(keycode, scancode) else {
            return false;
        };
        self.input.send(InputEvent::Key { code, pressed });
        true
    }

    pub fn text(&self, text: &str) -> bool {
        if self.video_paused() {
            return false;
        }
        let mut sent = false;
        for event in mouse::text_events(text) {
            self.input.send(event);
            sent = true;
        }
        sent
    }

    pub fn mouse_move(&self, dx: f32, dy: f32) {
        if self.video_paused() {
            return;
        }
        if let Some(event) = lock(&self.mouse).motion(dx, dy) {
            self.input.send(event);
        }
    }

    pub fn mouse_button(&self, button: i32, pressed: bool) -> bool {
        if self.video_paused() {
            return false;
        }
        let (known, event) = lock(&self.mouse).button(button, pressed);
        if let Some(event) = event {
            self.input.send(event);
        }
        known
    }

    pub fn mouse_wheel(&self, horizontal: f32, vertical: f32) {
        if self.video_paused() {
            return;
        }
        if let Some(event) = lock(&self.mouse).wheel(horizontal, vertical) {
            self.input.send(event);
        }
    }

    pub fn mouse_release(&self) {
        let released = lock(&self.mouse).release();
        for event in released {
            self.input.send(event);
        }
    }

    pub fn pad_key(&self, device_id: i32, keycode: i32, pressed: bool, at: Instant) -> bool {
        lock(&self.pads).on_key(device_id, keycode, pressed, at)
    }

    pub fn pad_motion(&self, device_id: i32, axes: &[f32], at: Instant) -> bool {
        lock(&self.pads).on_motion(device_id, &PadAxes::from_values(axes), at)
    }

    pub fn pad_added(&self, device_id: i32, key: PadKey) {
        lock(&self.pads).device_added(device_id, key);
    }

    pub fn pad_removed(&self, device_id: i32) {
        lock(&self.pads).device_removed(device_id);
    }
}
