use crate::AudioError;
use crate::processing::ProcessingOptions;

pub(crate) const ENABLED: bool = cfg!(all(
    any(target_os = "linux", target_os = "windows"),
    feature = "webrtc-apm"
));

pub(crate) const LABEL: &str = if ENABLED {
    "WebRTC 2.1 processing module (NS, AGC2, AEC3), FastEnhancer noise model and coroom VAD"
} else if cfg!(all(target_os = "android", feature = "aaudio")) {
    "Android voice processing (AEC, NS and AGC of the VOICE_COMMUNICATION preset, if the \
     device has them), coroom fallback for what it lacks and coroom VAD"
} else {
    "coroom fallback (noise gate and gain, no AEC) and coroom VAD"
};

#[cfg(all(
    any(target_os = "linux", target_os = "windows"),
    feature = "webrtc-apm"
))]
#[derive(Clone)]
pub(crate) struct Apm(std::sync::Arc<webrtc_audio_processing::Processor>);

#[cfg(all(
    any(target_os = "linux", target_os = "windows"),
    feature = "webrtc-apm"
))]
impl Apm {
    pub(crate) fn new(options: ProcessingOptions) -> Result<Option<Self>, AudioError> {
        if options.is_none() {
            return Ok(None);
        }
        let processor = webrtc_audio_processing::Processor::new(crate::SAMPLE_RATE_HZ)
            .map_err(|err| AudioError::Backend(format!("WebRTC processing: {err}")))?;
        let apm = Self(std::sync::Arc::new(processor));
        apm.configure(options);
        Ok(Some(apm))
    }

    pub(crate) fn configure(&self, options: ProcessingOptions) {
        use webrtc_audio_processing::config::{
            AdaptiveDigital, EchoCanceller, FixedDigital, GainController, GainController2,
            HighPassFilter, NoiseSuppression, NoiseSuppressionLevel,
        };
        self.0.set_config(webrtc_audio_processing::Config {
            high_pass_filter: Some(HighPassFilter::default()),
            echo_canceller: options.echo_cancellation.then_some(EchoCanceller::Full {
                stream_delay_ms: None,
            }),
            noise_suppression: options.noise_suppression.then_some(NoiseSuppression {
                level: NoiseSuppressionLevel::High,
                analyze_linear_aec_output: false,
            }),
            gain_controller: options
                .gain_control
                .then_some(GainController::GainController2(GainController2 {
                    input_volume_controller_enabled: false,
                    adaptive_digital: Some(AdaptiveDigital::default()),
                    fixed_digital: FixedDigital::default(),
                })),
            ..Default::default()
        });
    }

    pub(crate) fn analyze_render(&self, frame: &[f32]) {
        let _ = self.0.analyze_render_frame([frame]);
    }

    pub(crate) fn process_capture(&self, frame: &mut [f32]) -> Result<(), AudioError> {
        self.0
            .process_capture_frame([frame])
            .map_err(|err| AudioError::Backend(format!("WebRTC processing: {err}")))
    }
}

#[cfg(not(all(
    any(target_os = "linux", target_os = "windows"),
    feature = "webrtc-apm"
)))]
#[derive(Clone)]
pub(crate) enum Apm {}

#[cfg(not(all(
    any(target_os = "linux", target_os = "windows"),
    feature = "webrtc-apm"
)))]
impl Apm {
    pub(crate) fn new(_options: ProcessingOptions) -> Result<Option<Self>, AudioError> {
        Ok(None)
    }

    pub(crate) fn configure(&self, _options: ProcessingOptions) {
        match *self {}
    }

    pub(crate) fn analyze_render(&self, _frame: &[f32]) {
        match *self {}
    }

    pub(crate) fn process_capture(&self, _frame: &mut [f32]) -> Result<(), AudioError> {
        match *self {}
    }
}
