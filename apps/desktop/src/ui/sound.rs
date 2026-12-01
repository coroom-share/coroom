use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::settings::{Settings, SoundChoice, SoundEvent};
use super::tones::{self, Builtin};

pub const MAX_CUSTOM: Duration = Duration::from_secs(3);

pub const MAX_WAV_BYTES: u64 = 16 * 1024 * 1024;

const CUT_FADE: Duration = Duration::from_millis(60);

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Tone(Builtin),
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Playback {
    pub source: Source,
    pub fallback: Builtin,
    pub gain: f32,
    pub device: Option<String>,
}

pub fn playback(settings: &Settings, event: SoundEvent) -> Option<Playback> {
    let notifications = &settings.notifications;
    let sound = notifications.sound(event);
    if !sound.is_on() || notifications.volume == 0 {
        return None;
    }
    let fallback = event.default_tone();
    let source = match (sound.tone, &sound.file) {
        (SoundChoice::Tone(tone), _) => Source::Tone(tone),
        (SoundChoice::File, Some(file)) => Source::File(file.clone()),
        (SoundChoice::File, None) | (SoundChoice::Off, _) => return None,
    };
    Some(Playback {
        source,
        fallback,
        gain: notifications.gain(),
        device: settings.audio.speaker.clone(),
    })
}

pub fn play(request: &Playback) {
    let fallback = || stereo(&request.fallback.samples());
    let pcm = match &request.source {
        Source::Tone(tone) => stereo(&tone.samples()),
        Source::File(file) if !file.is_file() => {
            tracing::debug!(file = %file.display(), "the chosen tone is gone; the notice's own plays");
            fallback()
        }
        Source::File(file) => match read_wav(file) {
            Ok(wav) => wav.to_stereo_48k(MAX_CUSTOM),
            Err(err) => {
                if play_external(file, request.gain, request.device.as_deref()) {
                    return;
                }
                tracing::debug!(file = %file.display(), error = ?err, "could not play the chosen tone; the notice's own plays");
                fallback()
            }
        },
    };
    let pcm: Vec<i16> = tones::to_i16(&pcm, request.gain);
    if let Err(err) = play_pcm(request.device.as_deref(), &pcm) {
        tracing::debug!(error = %err, "the notice did not play");
    }
}

fn stereo(mono: &[f32]) -> Vec<f32> {
    mono.iter().flat_map(|s| [*s, *s]).collect()
}

fn play_pcm(device: Option<&str>, pcm: &[i16]) -> Result<(), String> {
    use coroom_session::audio::AudioError;
    match play_on(device, pcm) {
        Err(AudioError::NoSuchDevice(name)) if device.is_some() => {
            tracing::debug!(device = %name, "the chosen output is gone; the notice plays on the system's");
            play_on(None, pcm).map_err(|err| err.to_string())
        }
        other => other.map_err(|err| err.to_string()),
    }
}

fn play_on(device: Option<&str>, pcm: &[i16]) -> Result<(), coroom_session::audio::AudioError> {
    use coroom_session::audio::{AudioConfig, AudioFormat, DEVICE_LATENCY, playback_sink};
    let format = AudioFormat::GAME;
    let config = AudioConfig {
        format,
        device: device.map(str::to_owned),
        latency: DEVICE_LATENCY,
    };
    let mut sink = playback_sink(device, format)?;
    sink.start(&config)?;
    let frame = format.samples_per_frame();
    let frame_time = format.duration_of(frame);
    let mut buffer = Vec::with_capacity(frame);
    let mut ends_at = Instant::now();
    let result = (|| {
        for chunk in pcm.chunks(frame) {
            buffer.clear();
            buffer.extend_from_slice(chunk);
            buffer.resize(frame, 0);
            ends_at = sink.write(&buffer)?.played_at_estimate + frame_time;
        }
        let silence = vec![0; frame];
        let limit = Instant::now() + Duration::from_secs(1);
        while Instant::now() < ends_at && Instant::now() < limit {
            sink.write(&silence)?;
        }
        Ok(())
    })();
    sink.stop();
    result
}

#[cfg(target_os = "linux")]
fn play_external(file: &Path, gain: f32, device: Option<&str>) -> bool {
    use std::process::{Command, Stdio};
    let mut pw_play = Command::new("pw-play");
    pw_play
        .arg(format!("--volume={gain:.3}"))
        .arg("-P")
        .arg(r#"{ "application.name": "Coroom", "node.name": "coroom-aviso" }"#);
    if let Some(device) = device {
        pw_play.arg(format!("--target={device}"));
    }
    let mut paplay = Command::new("paplay");
    paplay
        .arg(format!(
            "--volume={}",
            (gain.clamp(0.0, 1.0) * 65_536.0) as u32
        ))
        .arg("--client-name=coroom")
        .arg("--property=application.name=coroom")
        .arg("--property=node.name=coroom-notice");
    if let Some(device) = device {
        paplay.arg(format!("--device={device}"));
    }
    for mut player in [pw_play, paplay] {
        let started = player
            .arg(file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = started else {
            continue;
        };
        let deadline = Instant::now() + MAX_CUSTOM;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        if status.is_none_or(|status| status.success()) {
            return true;
        }
    }
    false
}

#[cfg(not(target_os = "linux"))]
fn play_external(_file: &Path, _gain: f32, _device: Option<&str>) -> bool {
    false
}

#[cfg(test)]
mod tests;

mod wav;
pub use wav::*;

mod pick;
pub use pick::*;
