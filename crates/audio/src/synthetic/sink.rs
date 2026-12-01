use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::CaptureSink;
use super::recording::{Recording, lock};
use crate::{
    AudioConfig, AudioError, AudioFormat, AudioSink, DeviceCounters, FRAME_DURATION, Played, Render,
};

impl CaptureSink {
    pub const BUFFER: Duration = Duration::from_millis(20);

    pub fn new(channels: u16) -> Self {
        Self {
            channels: channels.clamp(1, 2),
            latency: crate::DEVICE_LATENCY,
            paced: true,
            pull: true,
            queued_until: None,
            recording: Arc::new(Mutex::new(Recording {
                channels: channels.clamp(1, 2),
                ..Recording::default()
            })),
            started: false,
            device: None,
        }
    }

    pub fn pushed(mut self) -> Self {
        self.pull = false;
        self
    }

    pub fn with_latency(mut self, latency: Duration) -> Self {
        self.latency = latency;
        self
    }

    pub fn unpaced(mut self) -> Self {
        self.paced = false;
        self
    }

    pub fn recording(&self) -> Arc<Mutex<Recording>> {
        Arc::clone(&self.recording)
    }
}

impl AudioSink for CaptureSink {
    fn format(&self) -> AudioFormat {
        AudioFormat {
            sample_rate_hz: crate::SAMPLE_RATE_HZ,
            channels: self.channels,
        }
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.channels = config.format.channels.clamp(1, 2);
        lock(&self.recording).channels = self.channels;
        self.started = true;
        Ok(())
    }

    fn wait_ready(&mut self) -> Result<(), AudioError> {
        if !self.started {
            return Err(AudioError::Stopped);
        }
        if let (true, Some(until)) = (self.paced, self.queued_until) {
            let now = Instant::now();
            let ready_at = until.checked_sub(Self::BUFFER - FRAME_DURATION);
            if let Some(ready_at) = ready_at
                && ready_at > now
            {
                std::thread::sleep(ready_at - now);
            }
        }
        Ok(())
    }

    fn write(&mut self, samples: &[i16]) -> Result<Played, AudioError> {
        if !self.started {
            return Err(AudioError::Stopped);
        }
        let format = self.format();
        let duration = format.duration_of(samples.len());
        let mut now = Instant::now();
        let mut queued_until = match self.queued_until {
            Some(until) if until >= now || !self.paced => until,
            Some(_) => {
                lock(&self.recording).underruns += 1;
                now
            }
            None => now,
        };
        if self.paced && queued_until > now + Self::BUFFER {
            std::thread::sleep(queued_until - (now + Self::BUFFER));
            now = Instant::now();
            if queued_until < now {
                queued_until = now;
            }
        }
        let played_at_estimate = queued_until + self.latency;
        self.queued_until = Some(queued_until + duration);
        let mut recording = lock(&self.recording);
        let offset = recording.samples.len();
        recording.samples.extend_from_slice(samples);
        recording.writes.push((played_at_estimate, offset));
        Ok(Played { played_at_estimate })
    }

    fn supports_pull(&self) -> bool {
        self.paced && self.pull
    }
    fn start_pull(&mut self, config: &AudioConfig, render: Render) -> Result<(), AudioError> {
        if !self.supports_pull() {
            return Err(AudioError::Unsupported(
                "synthetic sink without real-time pace or with a queue".to_owned(),
            ));
        }
        self.stop();
        self.start(config)?;
        self.start_device(render)
    }

    fn check(&mut self) -> Result<(), AudioError> {
        match &self.device {
            Some((_, thread)) if thread.is_finished() => Err(AudioError::DeviceLost),
            Some(_) => Ok(()),
            None => Err(AudioError::Stopped),
        }
    }

    fn stop(&mut self) {
        if let Some((stop, thread)) = self.device.take() {
            stop.store(true, Ordering::Release);
            let _ = thread.join();
        }
        self.started = false;
        self.queued_until = None;
    }

    fn device_counters(&self) -> DeviceCounters {
        DeviceCounters {
            underruns: lock(&self.recording).underruns,
            overruns: 0,
        }
    }

    fn describe(&self) -> String {
        "synthetic sink".to_owned()
    }
}
