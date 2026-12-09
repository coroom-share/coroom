use super::*;
use crate::SAMPLES_PER_CHANNEL;

#[test]
fn the_quality_changes_while_the_processor_runs() {
    let mut processor = VoiceProcessor::new(ProcessingOptions::default()).expect("processor");
    let model = ProcessingOptions::default().uses_model();
    let echo = processor.echo_cancellation();
    let mut frame = [0i16; SAMPLES_PER_CHANNEL];
    for quality in [
        NoiseQuality::Basic,
        NoiseQuality::Advanced,
        NoiseQuality::Standard,
    ] {
        let stage = NoiseStage::load(quality).expect("stage");
        assert_eq!(stage.quality(), quality);
        processor.set_noise(stage).expect("switch");
        assert_eq!(processor.noise_quality(), quality);
        assert_eq!(processor.echo_cancellation(), echo, "the AEC is kept");
        let expected = match (quality, model) {
            (NoiseQuality::Basic, _) | (_, false) => VoiceProcessor::new(ProcessingOptions {
                noise_quality: NoiseQuality::Basic,
                ..ProcessingOptions::default()
            })
            .expect("processor")
            .backend(),
            _ => "model",
        };
        assert_eq!(processor.backend(), expected, "{quality:?}");
        for _ in 0..10 {
            processor.process(&mut frame).expect("process");
        }
    }
}

#[test]
fn without_noise_suppression_a_quality_loads_no_model() {
    let mut processor = VoiceProcessor::new(ProcessingOptions {
        noise_suppression: false,
        ..ProcessingOptions::default()
    })
    .expect("processor");
    processor
        .set_noise(NoiseStage::load(NoiseQuality::Advanced).expect("stage"))
        .expect("switch");
    assert_ne!(processor.backend(), "model");
    assert_eq!(processor.noise_quality(), NoiseQuality::Advanced);
}
