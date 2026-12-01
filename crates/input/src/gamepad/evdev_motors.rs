use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use evdev::{Device, FFEffect, FFEffectCode, FFEffectData, FFEffectKind, FFReplay, FFTrigger};

use super::Motors;
use crate::Rumble;

pub const RUMBLE_HELP: &str = "if it vibrates in other programs, check that your user can \
     write to its /dev/input/event* (udev rules)";

#[derive(Debug)]
pub struct EvdevMotors {
    node: PathBuf,
    effect: Option<FFEffect>,
    playing: bool,
}

impl EvdevMotors {
    pub fn new(node: &Path) -> Self {
        Self {
            node: node.to_owned(),
            effect: None,
            playing: false,
        }
    }

    pub fn node(&self) -> &Path {
        &self.node
    }

    pub fn follow(&mut self, node: &Path) {
        if node != self.node {
            *self = Self::new(node);
        }
    }

    fn upload(&self, data: FFEffectData) -> Result<FFEffect, String> {
        let node = self.node.display();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.node)
            .map_err(|err| format!("cannot open {node} for writing: {err}"))?;
        let mut device = Device::from_fd(file.into()).map_err(|err| format!("{node}: {err}"))?;
        if !device
            .supported_ff()
            .is_some_and(|ff| ff.contains(FFEffectCode::FF_RUMBLE))
        {
            return Err("it has no rumble (force feedback)".to_owned());
        }
        device
            .upload_ff_effect(data)
            .map_err(|err| format!("it does not accept the rumble effect: {err}"))
    }

    fn apply(&mut self, rumble: Rumble) -> Result<(), String> {
        if !rumble.is_on() {
            if self.playing
                && let Some(effect) = self.effect.as_mut()
            {
                effect
                    .stop()
                    .map_err(|err| format!("it did not stop: {err}"))?;
            }
            self.playing = false;
            return Ok(());
        }
        let data = effect_data(rumble);
        let effect = match self.effect.take() {
            Some(mut effect) => {
                effect
                    .update(data)
                    .map_err(|err| format!("it does not accept the rumble effect: {err}"))?;
                effect
            }
            None => self.upload(data)?,
        };
        let effect = self.effect.insert(effect);
        if !self.playing {
            effect
                .play(1)
                .map_err(|err| format!("it does not vibrate: {err}"))?;
            self.playing = true;
        }
        Ok(())
    }
}

impl Motors for EvdevMotors {
    fn set(&mut self, rumble: Rumble) -> Result<(), String> {
        let applied = self.apply(rumble);
        if applied.is_err() {
            self.effect = None;
            self.playing = false;
        }
        applied
    }
}

fn effect_data(rumble: Rumble) -> FFEffectData {
    FFEffectData {
        direction: 0,
        trigger: FFTrigger::default(),
        replay: FFReplay {
            length: 0,
            delay: 0,
        },
        kind: FFEffectKind::Rumble {
            strong_magnitude: rumble.strong,
            weak_magnitude: rumble.weak,
        },
    }
}
