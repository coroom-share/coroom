#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sample {
    Int16,
    Int32 { valid_bits: u16 },
    Float32,
}

impl Sample {
    pub(crate) const fn bytes(self) -> usize {
        match self {
            Sample::Int16 => 2,
            Sample::Int32 { .. } | Sample::Float32 => 4,
        }
    }

    fn write(self, value: i16, out: &mut [u8]) {
        match self {
            Sample::Int16 => out[..2].copy_from_slice(&value.to_le_bytes()),
            Sample::Int32 { .. } => {
                out[..4].copy_from_slice(&(i32::from(value) << 16).to_le_bytes());
            }
            Sample::Float32 => {
                out[..4].copy_from_slice(&(f32::from(value) / 32_768.0).to_le_bytes());
            }
        }
    }

    fn read(self, bytes: &[u8]) -> i16 {
        match self {
            Sample::Int16 => i16::from_le_bytes([bytes[0], bytes[1]]),
            Sample::Int32 { .. } => {
                (i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) >> 16) as i16
            }
            Sample::Float32 => {
                let value = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                (value * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeviceFormat {
    pub(crate) sample: Sample,
    pub(crate) channels: usize,
}

impl DeviceFormat {
    pub(crate) const fn pcm16(channels: usize) -> Self {
        Self {
            sample: Sample::Int16,
            channels,
        }
    }

    pub(crate) const fn bytes_per_frame(&self) -> usize {
        self.channels * self.sample.bytes()
    }

    pub(crate) fn encode(&self, pcm: &[i16], channels: usize, out: &mut [u8]) -> usize {
        let channels = channels.max(1);
        let frame_bytes = self.bytes_per_frame();
        let sample_bytes = self.sample.bytes();
        let mut frames = 0;
        for (frame, bytes) in pcm
            .chunks_exact(channels)
            .zip(out.chunks_exact_mut(frame_bytes))
        {
            frames += 1;
            for (k, slot) in bytes.chunks_exact_mut(sample_bytes).enumerate() {
                let value = match (channels, self.channels) {
                    (ours, theirs) if ours == theirs => frame[k],
                    (2, 1) => ((i32::from(frame[0]) + i32::from(frame[1])) / 2) as i16,
                    (1, _) if k < 2 => frame[0],
                    (_, _) if k < frame.len() => frame[k],
                    _ => 0,
                };
                self.sample.write(value, slot);
            }
        }
        frames * frame_bytes
    }

    pub(crate) fn decode(&self, bytes: &[u8], channels: usize, out: &mut Vec<i16>) -> usize {
        let channels = channels.max(1);
        let frame_bytes = self.bytes_per_frame();
        let sample_bytes = self.sample.bytes();
        out.clear();
        let mut frames = 0;
        for frame in bytes.chunks_exact(frame_bytes) {
            frames += 1;
            let theirs = |k: usize| self.sample.read(&frame[k * sample_bytes..]);
            match (channels, self.channels) {
                (ours, device) if ours == device => out.extend((0..ours).map(theirs)),
                (1, device) => {
                    let sum: i32 = (0..device).map(|k| i32::from(theirs(k))).sum();
                    out.push((sum / device as i32) as i16);
                }
                (_, 1) => out.extend(std::iter::repeat_n(theirs(0), channels)),
                (ours, _) => out.extend((0..ours).map(theirs)),
            }
        }
        frames
    }
}

#[cfg(test)]
mod tests;
