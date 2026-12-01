use std::time::{Duration, Instant};

use coroom_session::audio::synthetic::Recording;
use coroom_session::{Permissions, Session};

use crate::common::TestServer;
use crate::peers::{allow_voice, guest, host, tail};
use crate::support::*;

fn level(recording: &Recording, freq: f64) -> f64 {
    tone_level(recording, freq, 2.0)
}

pub fn voice_round(server: &TestServer, relay: bool, permitted: bool) {
    let account = || {
        let mut account = server.config();
        account.force_relay = relay;
        account
    };
    let mut host = host(account(), false, Some(HOST_VOICE_HZ), true);
    let code = room_code(&host.session);
    let mut speaker = guest(account(), &code, None, Some(GUEST_VOICE_HZ));
    let mut listener = guest(account(), &code, None, None);
    allow_voice(&mut host.session, 2, true);
    if !permitted {
        let id = host
            .session
            .guests()
            .iter()
            .find(|status| status.fingerprint == speaker.session.fingerprint())
            .map(|status| status.guest)
            .expect("the speaker");
        host.session
            .set_permissions(id, Permissions::VIEW_ONLY)
            .expect("no voice");
    }
    let changed = Instant::now();
    let host_tape = host.speaker.as_ref().expect("host output");
    let mut taken = None;
    poll_until(
        "the voice to arrive",
        WAIT,
        Duration::from_millis(250),
        || {
            let at_host = tail(host_tape, 2);
            let at_speaker = tail(&speaker.speaker, 2);
            let at_listener = tail(&listener.speaker, 2);
            let speaker_summary = speaker.session.summary();
            let heard = level(&at_listener, HOST_VOICE_HZ) > HEARD
                && level(&at_speaker, HOST_VOICE_HZ) > HEARD;
            let ready = if permitted {
                heard
                    && level(&at_host, GUEST_VOICE_HZ) > HEARD
                    && level(&at_listener, GUEST_VOICE_HZ) > HEARD
                    && speaker_summary
                        .audio
                        .as_ref()
                        .is_some_and(|audio| audio.speaking.iter().any(|who| who == "host"))
                    && host.session.audio().talkers().iter().any(|who| *who != 0)
            } else {
                heard && changed.elapsed() >= Duration::from_millis(2_500)
            };
            taken = Some((at_host, at_speaker, at_listener, speaker_summary));
            ready
        },
    );
    let (at_host, at_speaker, at_listener, speaker_summary) = taken.expect("the measurements");
    println!(
        "relay {relay}, permitted {permitted}: host hears 660 Hz at {:.3}; the speaker hears \
         550 Hz at {:.3} and 660 Hz at {:.3}; the other hears 550 Hz at {:.3} and 660 Hz at {:.3}",
        level(&at_host, GUEST_VOICE_HZ),
        level(&at_speaker, HOST_VOICE_HZ),
        level(&at_speaker, GUEST_VOICE_HZ),
        level(&at_listener, HOST_VOICE_HZ),
        level(&at_listener, GUEST_VOICE_HZ),
    );
    print_audio("host", &host.session.summary());
    print_audio("speaking guest", &speaker_summary);
    print_audio("listening guest", &listener.session.summary());
    let at = |recording: &Recording, freq, heard: bool, what: &str| {
        let level = level(recording, freq);
        assert!(if heard { level > HEARD } else { level < ABSENT }, "{what}");
    };
    at(
        &at_listener,
        HOST_VOICE_HZ,
        true,
        "the other hears the host",
    );
    at(
        &at_speaker,
        GUEST_VOICE_HZ,
        false,
        "nobody hears themselves",
    );
    at(
        &at_speaker,
        HOST_VOICE_HZ,
        true,
        "the speaker hears the room either way: the permission is for speaking",
    );
    at(
        &at_host,
        GUEST_VOICE_HZ,
        permitted,
        "the host hears the guest only with permission",
    );
    at(
        &at_listener,
        GUEST_VOICE_HZ,
        permitted,
        "the other guest hears the first only with permission (forwarded)",
    );
    if permitted {
        let talkers = speaker_summary
            .audio
            .as_ref()
            .map(|audio| audio.speaking.clone())
            .unwrap_or_default();
        assert!(talkers.contains(&"host".to_owned()), "{talkers:?}");
        assert!(
            host.session.audio().talkers().iter().any(|who| *who != 0),
            "the host knows the guest is speaking"
        );
    } else {
        assert!(!speaker.session.audio().voice_allowed());
    }
    speaker.session.close();
    listener.session.close();
    host.session.close();
}

#[test]
fn b_voice_reaches_permitted_members_and_mixes() {
    let _serial = serial();
    let server = TestServer::start();
    voice_round(&server, false, true);
    voice_round(&server, false, false);
    drop(server);
}
