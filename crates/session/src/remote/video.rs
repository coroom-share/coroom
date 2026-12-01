use coroom_codec::EncoderSet;

#[derive(Debug, Clone, Default)]
pub struct VideoChange {
    pub encoders: Option<EncoderSet>,
    pub max_kbps: Option<u32>,
    pub max_size: Option<(u32, u32)>,
    pub fps: Option<u32>,
}

impl VideoChange {
    pub fn normalized(mut self) -> Self {
        if let Some(size) = self.max_size.as_mut() {
            *size = even(*size);
        }
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        if let Some((width, height)) = self.max_size
            && (width < 2 || height < 2)
        {
            return Err(format!(
                "the maximum resolution needs at least 2×2 pixels, not {width}×{height}"
            ));
        }
        if self.fps == Some(0) {
            return Err("fps cannot be 0".into());
        }
        Ok(())
    }
}

fn even((width, height): (u32, u32)) -> (u32, u32) {
    (width & !1, height & !1)
}
