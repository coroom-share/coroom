use super::apps::app_display_name;
use super::registry::default_name;
use super::stream::{format_param, valid_name};
use super::*;
use crate::{AudioConfig, AudioError, AudioFormat, AudioSink, AudioSource};

fn assert_send<T: Send>() {}

#[test]
fn default_metadata_values_give_the_node_name() {
    assert_eq!(
        default_name(r#"{"name":"alsa_input.usb-example-00.analog-stereo"}"#).as_deref(),
        Some("alsa_input.usb-example-00.analog-stereo")
    );
    assert_eq!(
        default_name(r#"{ "name": "example" }"#).as_deref(),
        Some("example")
    );
    assert_eq!(default_name("{}"), None);
    assert_eq!(default_name(r#"{"name":""}"#), None);
}

#[test]
fn the_alsa_wrapper_shows_the_executable_instead() {
    assert_eq!(app_display_name("Browser", "browser", "n"), "Browser");
    assert_eq!(
        app_display_name("ALSA plug-in [player.bin]", "player.bin", "n"),
        "player"
    );
    assert_eq!(
        app_display_name("ALSA plug-in [player.bin]", "", "n"),
        "player"
    );
    assert_eq!(app_display_name("", "/usr/bin/game.x86_64", "n"), "game");
    assert_eq!(
        app_display_name("", "", "alsa_playback.player"),
        "alsa_playback.player"
    );
    assert_eq!(app_display_name("  ", "", "n"), "n");
}

#[test]
fn backends_are_send_and_describe_themselves() {
    assert_send::<MonitorSource>();
    assert_send::<MicSource>();
    assert_send::<PlaybackSink>();
    assert!(MonitorSource::app("game").describe().contains("game"));
    assert!(MicSource::new(None).describe().contains("microphone"));
    assert!(
        PlaybackSink::new(Some("headphones".into()), AudioFormat::GAME)
            .describe()
            .contains("headphones")
    );
}

#[test]
fn the_format_parameter_serializes() {
    assert!(format_param(AudioFormat::GAME).is_ok_and(|bytes| !bytes.is_empty()));
    assert!(format_param(AudioFormat::VOICE).is_ok_and(|bytes| !bytes.is_empty()));
    assert!(valid_name("").is_err() && valid_name("a\0b").is_err());
}

#[test]
fn unstarted_streams_say_so() {
    let mut mic = MicSource::new(None);
    assert_eq!(mic.read(&mut Vec::new()), Err(AudioError::Stopped));
    let mut sink = PlaybackSink::new(None, AudioFormat::VOICE);
    assert!(matches!(sink.write(&[0; 480]), Err(AudioError::Stopped)));
}

#[test]
fn real_streams_when_a_daemon_is_running() {
    let mut sink = PlaybackSink::new(None, AudioFormat::GAME);
    match sink.start(&AudioConfig::game()) {
        Err(AudioError::Unsupported(why)) => {
            eprintln!("no PipeWire: test skipped ({why})");
            return;
        }
        Err(err) => panic!("{err}"),
        Ok(()) => {}
    }
    let mut monitor = MonitorSource::system();
    monitor.start(&AudioConfig::game()).expect("monitor");
    let mut frame = Vec::new();
    for _ in 0..10 {
        sink.write(&[0; 960]).expect("play");
    }
    let captured = monitor.read(&mut frame).expect("capture");
    assert_eq!(captured.samples, 960);
    assert!(!list_devices().expect("devices").is_empty());
}
