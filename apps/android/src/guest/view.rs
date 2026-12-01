use super::*;

impl Guest {
    pub fn audio(&self) -> &AudioControl {
        &self.audio
    }

    pub fn send_chat(&self, text: &str) -> Result<(), Failure> {
        lock(&self.session)
            .as_ref()
            .ok_or_else(|| {
                Failure::new(Sentence::new("chat_error_ended"), "no longer in the room")
            })?
            .send_chat(text)
            .map_err(Failure::from)
    }

    pub fn stats(&self) -> serde_json::Value {
        let session = lock(&self.session);
        let Some(session) = session.as_ref() else {
            return serde_json::Value::Null;
        };
        stats_json(
            &session.summary(),
            session.link().as_ref(),
            self.relayed.load(Ordering::Acquire),
        )
    }

    pub fn cursor(&self) -> Option<(u64, f64, f64, bool, u64)> {
        let (seq, state) = self.cursor.current();
        let state = state?;
        let rect = lock(&self.touch).video_rect()?;
        let (frame_w, _) = self.input.host_frame_size()?;
        let scale = rect.width / f64::from(frame_w.max(1));
        Some((
            seq,
            rect.x + f64::from(state.x) * scale,
            rect.y + f64::from(state.y) * scale,
            state.visible,
            state.shape_id,
        ))
    }

    pub fn cursor_shape(&self, shape_id: u64) -> Option<(u32, u32, f64, u32, u32, Vec<i32>)> {
        let shape = self.cursor.shape(shape_id)?;
        let scale = match (lock(&self.touch).video_rect(), self.input.host_frame_size()) {
            (Some(rect), Some((frame_w, _))) => rect.width / f64::from(frame_w.max(1)),
            _ => 1.0,
        };
        let pixels = shape
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[r, g, b, a]| i32::from_be_bytes([a, r, g, b]))
            .collect();
        Some((
            shape.width,
            shape.height,
            scale,
            shape.hotspot_x,
            shape.hotspot_y,
            pixels,
        ))
    }
}
