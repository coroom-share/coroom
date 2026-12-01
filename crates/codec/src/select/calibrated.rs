use std::fmt;
use std::time::Duration;

use super::encoders::open_one;
use crate::calibrate::{self, CachedChoice, CalibrationCache, CalibrationKey, CalibrationResult};
use crate::{Backend, CodecError, Encoder, EncoderConfig, EncoderSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calibrated {
    pub backend: Backend,
    pub p95: Duration,
    pub p50: Duration,
    pub kbit_s: u32,
    pub from_cache: bool,
    pub results: Vec<CalibrationResult>,
}

impl fmt::Display for Calibrated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} chosen by calibration{}: p95 {:.1} ms, p50 {:.1} ms",
            self.backend,
            if self.from_cache { " (stored)" } else { "" },
            self.p95.as_secs_f64() * 1000.0,
            self.p50.as_secs_f64() * 1000.0
        )
    }
}

impl Calibrated {
    fn cached(backend: Backend, choice: &CachedChoice) -> Self {
        Self {
            backend,
            p95: choice.p95(),
            p50: choice.p50(),
            kbit_s: choice.kbit_s,
            from_cache: true,
            results: Vec::new(),
        }
    }
}

impl EncoderSet {
    pub fn open_calibrated(
        &self,
        config: &EncoderConfig,
    ) -> Result<(Box<dyn Encoder>, Option<Calibrated>), CodecError> {
        let candidates = self.candidates(config);
        if candidates.len() < 2 {
            return self.open(config).map(|encoder| (encoder, None));
        }
        let key = CalibrationKey::of(config);
        let mut cache = CalibrationCache::load(self.calibration_cache.as_deref());
        let cached = calibrate::remembered(&key).or_else(|| cache.lookup(&key).cloned());
        if let Some(cached) = cached
            && let Some(backend) = cached.backend()
            && candidates.contains(&backend)
        {
            match open_one(config, backend) {
                Ok(encoder) => {
                    calibrate::remember(&cached);
                    return Ok((encoder, Some(Calibrated::cached(backend, &cached))));
                }
                Err(_) => {
                    calibrate::forget_remembered(&key);
                    cache.forget(&key);
                }
            }
        }
        let results = calibrate::calibrate(&candidates, config);
        if results.iter().all(|result| !result.opened) {
            let notes: Vec<String> = results.iter().map(ToString::to_string).collect();
            #[cfg(feature = "ffmpeg")]
            crate::ffmpeg::log_warning(&format!(
                "calibration of {} in {}: no candidate measured ({})",
                config.codec,
                config.format,
                notes.join("; ")
            ));
            #[cfg(not(feature = "ffmpeg"))]
            drop(notes);
        }
        let mut ranked: Vec<&CalibrationResult> =
            results.iter().filter(|result| result.opened).collect();
        ranked.sort_by_key(|result| calibrate::rank(result));
        for result in ranked {
            if let Ok(encoder) = open_one(config, result.backend) {
                let choice = calibrate::choice_from(key.clone(), result);
                calibrate::remember(&choice);
                let _ = cache.store(choice);
                let calibrated = Calibrated {
                    backend: result.backend,
                    p95: result.p95,
                    p50: result.p50,
                    kbit_s: result.kbit_s,
                    from_cache: false,
                    results: results.clone(),
                };
                return Ok((encoder, Some(calibrated)));
            }
        }
        self.open(config).map(|encoder| (encoder, None))
    }

    pub fn open_remembered(
        &self,
        config: &EncoderConfig,
    ) -> Result<(Box<dyn Encoder>, Option<Calibrated>), CodecError> {
        let candidates = self.candidates(config);
        if candidates.len() < 2 {
            return self.open(config).map(|encoder| (encoder, None));
        }
        let key = CalibrationKey::of(config);
        let mut choices = calibrate::remembered_all();
        choices.extend(
            CalibrationCache::load(self.calibration_cache.as_deref())
                .entries()
                .iter()
                .cloned(),
        );
        let mut ranked: Vec<(u8, CachedChoice)> = choices
            .into_iter()
            .filter(|choice| {
                choice.key.adapter == key.adapter && choice.key.pixel_format == key.pixel_format
            })
            .map(|choice| {
                let rank = if choice.key == key {
                    0
                } else if choice.key.resolution_class == key.resolution_class {
                    1
                } else {
                    2
                };
                (rank, choice)
            })
            .collect();
        ranked.sort_by_key(|(rank, choice)| {
            let fits = choice
                .peak_ratio_milli
                .is_some_and(|milli| f64::from(milli) / 1000.0 <= calibrate::PEAK_TOLERANCE);
            (*rank, !fits, choice.p95_us)
        });
        let mut tried = Vec::new();
        for (rank, choice) in ranked {
            let Some(backend) = choice.backend() else {
                continue;
            };
            if !candidates.contains(&backend) || tried.contains(&backend) {
                continue;
            }
            tried.push(backend);
            if let Ok(encoder) = open_one(config, backend) {
                let calibrated = (rank == 0).then(|| Calibrated::cached(backend, &choice));
                return Ok((encoder, calibrated));
            }
        }
        self.open(config).map(|encoder| (encoder, None))
    }
}
