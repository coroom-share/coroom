use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Wav {
    pub rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl Wav {
    pub fn to_stereo_48k(&self, max: Duration) -> Vec<f32> {
        let channels = usize::from(self.channels.max(1));
        let frames = self.samples.len() / channels;
        let take = |frame: usize, channel: usize| {
            self.samples[frame * channels + channel.min(channels - 1)]
        };
        let ratio = f64::from(self.rate) / f64::from(tones::RATE);
        let out_frames = ((frames as f64 / ratio).floor() as usize)
            .min((max.as_secs_f64() * f64::from(tones::RATE)) as usize);
        let cut = out_frames < (frames as f64 / ratio).floor() as usize;
        let fade = (CUT_FADE.as_secs_f64() * f64::from(tones::RATE)) as usize;
        let mut out = Vec::with_capacity(out_frames * 2);
        for index in 0..out_frames {
            let position = index as f64 * ratio;
            let at = position.floor() as usize;
            let next = (at + 1).min(frames.saturating_sub(1));
            let weight = (position - at as f64) as f32;
            let left = out_frames - index;
            let gain = if cut && left < fade {
                left as f32 / fade as f32
            } else {
                1.0
            };
            for channel in 0..2 {
                let a = take(at, channel);
                let b = take(next, channel);
                out.push((a + (b - a) * weight) * gain);
            }
        }
        out
    }
}

pub fn decode_wav(bytes: &[u8]) -> Result<Wav, String> {
    let u16_at = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let u32_at = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".to_owned());
    }
    let mut at = 12;
    let mut format: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while let (Some(id), Some(size)) = (bytes.get(at..at + 4), u32_at(at + 4)) {
        let body = at + 8;
        let end = body.saturating_add(size as usize).min(bytes.len());
        match id {
            b"fmt " => {
                let mut tag = u16_at(body).ok_or("incomplete fmt")?;
                let channels = u16_at(body + 2).ok_or("incomplete fmt")?;
                let rate = u32_at(body + 4).ok_or("incomplete fmt")?;
                let bits = u16_at(body + 14).ok_or("incomplete fmt")?;
                if tag == 0xFFFE {
                    tag = u16_at(body + 24).ok_or("incomplete fmt")?;
                }
                format = Some((tag, channels, rate, bits));
            }
            b"data" => data = Some(&bytes[body..end]),
            _ => {}
        }
        at = body.saturating_add(size as usize + (size as usize & 1));
    }
    let (tag, channels, rate, bits) = format.ok_or("WAV without format")?;
    let data = data.ok_or("WAV without data")?;
    if channels == 0 || rate == 0 {
        return Err("WAV without channels".to_owned());
    }
    let samples: Vec<f32> = match (tag, bits) {
        (1, 8) => data
            .iter()
            .map(|b| (f32::from(*b) - 128.0) / 128.0)
            .collect(),
        (1, 16) => data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| f32::from(i16::from_le_bytes(*b)) / 32_768.0)
            .collect(),
        (1, 24) => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0)
            .collect(),
        (1, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| i32::from_le_bytes(*b) as f32 / 2_147_483_648.0)
            .collect(),
        (3, 32) => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b).clamp(-1.0, 1.0))
            .collect(),
        (3, 64) => data
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| f64::from_le_bytes(*b).clamp(-1.0, 1.0) as f32)
            .collect(),
        _ => {
            return Err(format!(
                "WAV with an unreadable format ({tag}, {bits} bits)"
            ));
        }
    };
    Ok(Wav {
        rate,
        channels,
        samples,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum WavError {
    Unreadable(String),
    NotWav,
    TooLarge,
    Undecodable(String),
}

pub fn read_wav(path: &Path) -> Result<Wav, WavError> {
    use std::io::Read;
    let unreadable = |err: std::io::Error| WavError::Unreadable(err.to_string());
    let mut file = std::fs::File::open(path).map_err(unreadable)?;
    let meta = file.metadata().map_err(unreadable)?;
    if !meta.is_file() {
        return Err(WavError::Unreadable("not a file".to_owned()));
    }
    let mut header = [0; 12];
    match file.read_exact(&mut header) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
            return Err(WavError::NotWav);
        }
        Err(err) => return Err(unreadable(err)),
    }
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return Err(WavError::NotWav);
    }
    if meta.len() > MAX_WAV_BYTES {
        return Err(WavError::TooLarge);
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    bytes.extend_from_slice(&header);
    file.take(MAX_WAV_BYTES - header.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > MAX_WAV_BYTES {
        return Err(WavError::TooLarge);
    }
    decode_wav(&bytes).map_err(WavError::Undecodable)
}

pub fn check_tone(path: &Path) -> Result<(), String> {
    let wav = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"));
    if cfg!(target_os = "windows") && !wav {
        return Err(t!("settings-tone-only-wav").to_owned());
    }
    let readable = std::fs::File::open(path)
        .and_then(|file| file.metadata())
        .is_ok_and(|meta| meta.is_file());
    if !readable {
        return Err(t!("settings-tone-not-can-read").to_owned());
    }
    if wav {
        read_wav(path).map_err(|err| match err {
            WavError::Unreadable(_) => t!("settings-tone-not-can-read").to_owned(),
            WavError::TooLarge => t!(
                "settings-tone-too-large",
                mib = MAX_WAV_BYTES / (1024 * 1024)
            ),
            WavError::NotWav | WavError::Undecodable(_) => {
                t!("settings-tone-wav-not-reads").to_owned()
            }
        })?;
    }
    Ok(())
}
