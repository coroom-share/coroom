use std::time::Instant;

use coroom_audio::*;

struct Silence;

impl AudioSource for Silence {
    fn format(&self) -> AudioFormat {
        AudioFormat::GAME
    }

    fn start(&mut self, _config: &AudioConfig) -> Result<(), AudioError> {
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        let needed = self.format().samples_per_frame();
        out.clear();
        out.resize(needed, 0);
        Ok(Captured {
            samples: needed,
            captured_at: Instant::now(),
            channels: 2,
        })
    }

    fn stop(&mut self) {}
}

fn assert_send<T: Send + ?Sized>() {}

#[test]
fn audio_source_is_send_and_object_safe() {
    assert_send::<dyn AudioSource>();
    assert_send::<dyn AudioSink>();
    let mut source: Box<dyn AudioSource> = Box::new(Silence);
    source.start(&AudioConfig::game()).expect("start");
    let mut buffer = vec![1.0; 1024];
    assert_eq!(source.read_frame(&mut buffer), Ok(960));
    assert!(buffer[..960].iter().all(|sample| *sample == 0.0));
    let mut short = [0.0; 10];
    assert!(matches!(
        source.read_frame(&mut short),
        Err(AudioError::BufferTooSmall { needed: 960, .. })
    ));
}

#[test]
fn ten_millisecond_frames_at_48_khz() {
    assert_eq!(AudioFormat::VOICE.samples_per_frame(), 480);
    assert_eq!(AudioFormat::GAME.samples_per_frame(), 960);
    assert_eq!(SAMPLES_PER_CHANNEL, 480);
    assert_eq!(AudioFormat::GAME.duration_of(960), FRAME_DURATION);
}

#[test]
fn conversions_and_levels() {
    let mut f = [0.0f32; 3];
    i16_to_f32(&[0, 16_384, -32_768], &mut f);
    assert_eq!(f, [0.0, 0.5, -1.0]);
    let mut back = [0i16; 3];
    f32_to_i16(&[0.0, 0.5, 2.0], &mut back);
    assert_eq!(back, [0, 16_384, 32_767]);
    assert_eq!(rms_dbfs(&[0; 480]), -120.0);
    let full: Vec<i16> = (0..480)
        .map(|i| if i % 2 == 0 { 32_767 } else { -32_767 })
        .collect();
    assert!(rms_dbfs(&full).abs() < 0.01);
}

#[test]
fn game_capture_reads_in_words() {
    assert_eq!(
        GameCapture::Process(42).to_string(),
        "process 42 and its children"
    );
    assert!(game_source(&GameCapture::None).expect("nothing").is_none());
    assert!(!status().is_empty());
}
