use std::time::Duration;

use coroom_session::Session;
use coroom_session::audio::synthetic::{CaptureSink, ToneSource};

use crate::common::TestServer;
use crate::peers::{Tape, allow_voice, guest, host, tail};
use crate::support::*;

#[test]
fn f_devices_and_the_voice_volume_change_live() {
    const OTHER_MIC_HZ: f64 = 770.0;
    let wait = |what: &str, condition: Box<dyn FnMut() -> bool + '_>| {
        poll_until(what, WAIT, Duration::from_millis(250), condition);
    };
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config(), false, Some(HOST_VOICE_HZ), false);
    let code = room_code(&host.session);
    let mut listener = guest(server.config(), &code, None, None);
    allow_voice(&mut host.session, 1, true);
    let level = |tape_: &Tape, freq| tone_level(&tail(tape_, 1), freq, 1.0);
    wait(
        "the host voice",
        Box::new(|| level(&listener.speaker, HOST_VOICE_HZ) > HEARD),
    );
    assert_eq!(
        host.session
            .audio()
            .replace_mic(Box::new(ToneSource::new(OTHER_MIC_HZ, 1))),
        Ok(()),
        "the voice thread adopts it"
    );
    wait(
        "the new microphone",
        Box::new(|| {
            level(&listener.speaker, OTHER_MIC_HZ) > HEARD
                && level(&listener.speaker, HOST_VOICE_HZ) < ABSENT
        }),
    );
    let mut full = level(&listener.speaker, OTHER_MIC_HZ);
    wait(
        "the new microphone to settle",
        Box::new(|| {
            std::thread::sleep(Duration::from_millis(250));
            let now = level(&listener.speaker, OTHER_MIC_HZ);
            let settled = (now / full - 1.0).abs() < 0.05;
            full = now;
            settled
        }),
    );
    println!("after changing the microphone: {OTHER_MIC_HZ} Hz at {full:.3}");
    host.session.audio().set_mic_gain(0.5);
    wait(
        "the voice to drop",
        Box::new(|| level(&listener.speaker, OTHER_MIC_HZ) / full < 0.65),
    );
    let mut half = 0.0;
    let mut in_range = 0;
    wait(
        "the voice at half",
        Box::new(|| {
            half = level(&listener.speaker, OTHER_MIC_HZ);
            if (0.35..0.65).contains(&(half / full)) {
                in_range += 1;
            } else {
                in_range = 0;
            }
            in_range >= 2
        }),
    );
    println!("at half: {half:.3} (before {full:.3})");
    let audio = listener.session.audio();
    let format = audio.speaker_format().expect("format of the output in use");
    assert_eq!(format.channels, 2);
    let sink = CaptureSink::new(2);
    let new_tape = sink.recording();
    assert_eq!(audio.replace_speaker(Box::new(sink)), Ok(()), "opens");
    wait(
        "the new output",
        Box::new(|| level(&new_tape, OTHER_MIC_HZ) > HEARD / 2.0),
    );
    println!("on the new output: {:.3}", level(&new_tape, OTHER_MIC_HZ));
    assert_eq!(listener.session.end_reason(), None, "without reconnecting");
    listener.session.close();
    host.session.close();
    drop(server);
}
