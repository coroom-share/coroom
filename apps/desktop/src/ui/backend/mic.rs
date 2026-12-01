use super::*;

pub(crate) struct RunningMicTest {
    pub(crate) mic: Option<String>,
    pub(crate) speaker: Option<String>,
    pub(crate) hear: bool,
    pub(crate) stop: AtomicBool,
    pub(crate) gain: std::sync::atomic::AtomicU32,
}

impl RunningMicTest {
    pub(crate) fn new(request: &MicTest) -> Self {
        let test = Self {
            mic: request.mic.clone(),
            speaker: request.speaker.clone(),
            hear: request.hear,
            stop: AtomicBool::new(false),
            gain: std::sync::atomic::AtomicU32::new(1.0f32.to_bits()),
        };
        test.set_gain(request.gain);
        test
    }

    pub(crate) fn same_devices(&self, request: &MicTest) -> bool {
        self.mic == request.mic
            && self.hear == request.hear
            && (!self.hear || self.speaker == request.speaker)
    }

    pub(crate) fn set_gain(&self, gain: f32) {
        let gain = if gain.is_finite() {
            gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.gain.store(gain.to_bits(), Ordering::Release);
    }

    fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Ordering::Acquire))
    }
}

pub(crate) const MIC_LEVEL_PERIOD: Duration = Duration::from_millis(50);

pub fn mic_level(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let energy: f64 = samples
        .iter()
        .map(|sample| {
            let value = f64::from(*sample) / 32768.0;
            value * value
        })
        .sum();
    let rms = (energy / samples.len() as f64).sqrt();
    if rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db + 60.0) / 60.0).clamp(0.0, 1.0) as f32
}

pub(crate) fn run_mic_test(request: &MicTest, running: &RunningMicTest, notify: &Notify) {
    use coroom_session::audio::{AudioConfig, AudioFormat, DEVICE_LATENCY};
    let fail = |err: MicTestError| notify(Message::Event(Event::MicLevel(Err(err))));
    let mut mic = match coroom_session::audio::mic_source(request.mic.as_deref()) {
        Ok(mic) => mic,
        Err(err) => return fail(MicTestError::Mic(err)),
    };
    if let Err(err) = mic.start(&AudioConfig::voice()) {
        return fail(MicTestError::Mic(err));
    }
    let mut speaker = None;
    if request.hear {
        let config = AudioConfig {
            format: AudioFormat::VOICE,
            device: None,
            latency: DEVICE_LATENCY,
        };
        match coroom_session::audio::playback_sink(request.speaker.as_deref(), AudioFormat::VOICE)
            .and_then(|mut sink| sink.start(&config).map(|()| sink))
        {
            Ok(sink) => speaker = Some(sink),
            Err(err) => {
                mic.stop();
                return fail(MicTestError::Speaker(err));
            }
        }
    }
    let mut frame = Vec::new();
    let mut peak = 0.0f32;
    let mut last = Instant::now();
    while !running.stop.load(Ordering::Acquire) {
        if let Err(err) = mic.read(&mut frame) {
            fail(MicTestError::Mic(err));
            break;
        }
        let gain = running.gain();
        if gain != 1.0 {
            for sample in &mut frame {
                *sample = (f32::from(*sample) * gain).clamp(-32768.0, 32767.0) as i16;
            }
        }
        peak = peak.max(mic_level(&frame));
        if let Some(sink) = speaker.as_mut()
            && let Err(err) = sink.write(&frame)
        {
            fail(MicTestError::Speaker(err));
            break;
        }
        if last.elapsed() >= MIC_LEVEL_PERIOD {
            notify(Message::Event(Event::MicLevel(Ok(peak))));
            peak = 0.0;
            last = Instant::now();
        }
    }
    mic.stop();
    if let Some(mut sink) = speaker {
        sink.stop();
    }
}
