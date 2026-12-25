use coroom_session::audio::{AudioConfig, AudioError, AudioSource, Captured};

use super::mic::ClosedMic;
use super::*;

fn state(x: i32, shape_id: u64) -> CursorState {
    CursorState {
        x,
        y: 10,
        visible: true,
        shape_id,
    }
}

fn shape(shape_id: u64) -> Arc<CursorShape> {
    Arc::new(CursorShape {
        shape_id,
        width: 1,
        height: 1,
        hotspot_x: 0,
        hotspot_y: 0,
        rgba: vec![0x11, 0x22, 0x33, 0x44],
    })
}

#[test]
fn the_cursor_slot_counts_changes_and_keeps_recent_shapes() {
    let slot = CursorSlot::default();
    assert_eq!(slot.current(), (0, None));
    slot.update(state(1, 1), Some(shape(1)));
    slot.update(state(1, 1), None);
    assert_eq!(slot.current().0, 1, "the same value is no change");
    slot.update(state(2, 1), None);
    assert_eq!(slot.current(), (2, Some(state(2, 1))));
    for id in 2..=(CURSOR_SHAPES as u64 + 1) {
        slot.update(state(3, id), Some(shape(id)));
    }
    assert!(slot.shape(1).is_none(), "the oldest is forgotten");
    assert!(slot.shape(CURSOR_SHAPES as u64 + 1).is_some());
}

#[test]
fn stats_show_the_recent_rates_like_the_desktop() {
    let mut summary = LatencyLedger::new().summary();
    summary.fps = 30.0;
    summary.bitrate_kbps = 6_000.0;
    summary.fps_recent = 60.0;
    summary.bitrate_recent_kbps = 18_400.0;
    let stats = stats_json(&summary, None, true);
    assert_eq!(stats["fps"], 60.0);
    assert_eq!(stats["kbps"], 18_400.0);
    assert_eq!(stats["relayed"], true);
    assert!(stats["rtt_ms"].is_null(), "no link yet");
}

fn decoder(name: &str, mime: &str, low_latency: bool) -> AndroidDecoderInfo {
    serde_json::from_value(serde_json::json!({
        "name": name,
        "mime": mime,
        "hardware": true,
        "low_latency": low_latency,
        "max_width": 1920,
        "max_height": 1080,
        "max_fps": 60,
    }))
    .expect("decoder")
}

#[test]
fn the_log_names_the_mediacodec_component_of_the_codec() {
    let choices = coroom_session::codec::mediacodec::info::choose(vec![
        decoder("OMX.example.avc", "video/avc", false),
        decoder("c2.example.avc.decoder", "video/avc", true),
        decoder("c2.example.hevc.decoder", "video/hevc", true),
    ]);
    assert_eq!(
        decoder_line(&choices, Codec::H264),
        "H.264 with MediaCodec c2.example.avc.decoder (fallback: OMX.example.avc)"
    );
    assert_eq!(
        decoder_line(&choices, Codec::Hevc),
        "HEVC with MediaCodec c2.example.hevc.decoder"
    );
    assert_eq!(
        decoder_line(&choices, Codec::Av1),
        "AV1: no MediaCodec component"
    );
    assert_eq!(
        decoders_line(&choices),
        "HEVC: c2.example.hevc.decoder \u{b7} H.264: c2.example.avc.decoder, OMX.example.avc"
    );
    assert_eq!(decoders_line(&[]), "none");
}

#[test]
fn pads_are_listed_once_per_key() {
    let devices = Devices::default();
    let key = PadKey {
        vendor: 0x045e,
        product: 0x0b13,
        name: "Example gamepad".to_owned(),
    };
    lock(&devices.pads).push((5, key.clone()));
    lock(&devices.pads).push((6, key));
    let list = pad_list(&devices);
    assert_eq!(list.as_array().map(Vec::len), Some(1));
    assert_eq!(list[0]["name"], "Example gamepad");
}

struct Device;

impl AudioSource for Device {
    fn format(&self) -> AudioFormat {
        AudioFormat::VOICE
    }

    fn start(&mut self, _config: &AudioConfig) -> Result<(), AudioError> {
        unreachable!("opened without permission")
    }

    fn read(&mut self, _out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        unreachable!("read without permission")
    }

    fn stop(&mut self) {}
}

#[test]
fn a_closed_microphone_is_silent_and_leaves_the_device_alone() {
    let mut mic = ClosedMic(Box::new(Device));
    mic.start(&AudioConfig::voice()).expect("nothing to open");
    let mut frame = vec![7; 3];
    let captured = mic.read(&mut frame).expect("silence");
    assert_eq!(captured.samples, AudioFormat::VOICE.samples_per_frame());
    assert_eq!(frame, vec![0; captured.samples]);
}
