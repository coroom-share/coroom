use super::*;
use coroom_session::loopback::LoopbackConfig;

fn server() -> ServerEntry {
    ServerEntry {
        url: "https://coroom.example.com".to_owned(),
        fingerprint: Some("ab".repeat(32)),
        tcp_port: Some(4443),
        username: None,
    }
}

pub(super) fn backend(notify: Notify) -> Backend {
    Backend::new(
        notify,
        Arc::new(|| {}),
        None,
        DecodeOutput::Cpu,
        PathBuf::new(),
        None,
    )
}

#[test]
fn options_come_from_the_server_and_the_settings() {
    let account = account_options(&server());
    assert_eq!(
        account.server.as_deref(),
        Some("https://coroom.example.com")
    );
    assert_eq!(account.trust_fingerprint, Some("ab".repeat(32)));
    assert_eq!(account.tcp_port, Some(4443));
    assert!(!account.headless);
    let mut settings = Settings::default();
    settings.video.decoder = DecoderChoice::Software;
    settings.audio.voice_mode = VoiceMode::PushToTalk;
    settings.network.local_port = 5000;
    let join = join_options(&account, &settings, "K7Q2MZ".into());
    assert_eq!(join.code, "K7Q2MZ");
    assert_eq!(join.net.server, account.server);
    assert_eq!(join.net.local_port, Some(5000));
    assert_eq!(
        join.decoder,
        Some(coroom_session::codec::DecoderBackend::Software)
    );
    assert_eq!(
        join.audio.ptt,
        Some(settings.audio.push_to_talk_key.clone())
    );
    assert_eq!(join.yuv444, settings.video.chroma_444);
    settings.audio.voice_mode = VoiceMode::default();
    settings.network.local_port = 0;
    settings.video.decoder = DecoderChoice::Auto;
    let join = join_options(&account, &settings, "K7Q2MZ".into());
    assert_eq!(join.net.local_port, None);
    assert_eq!(join.decoder, None);
}

#[test]
fn a_fresh_backend_has_no_guest_nor_probe() {
    let (notify, _rx) = recorder();
    let mut backend = backend(notify);
    assert!(backend.guest_controls().is_none());
    assert!(backend.finish_probe().is_none());
    assert_eq!(backend.hdr_display, None);
    backend.set_hdr_display(true);
    assert_eq!(backend.hdr_display, Some(true));
}

#[test]
fn a_local_probe_starts_and_finishes_with_its_summary() {
    let (notify, rx) = recorder();
    let mut backend = backend(notify);
    let options = ProbeOptions::h264(
        Source::Synthetic,
        LoopbackConfig {
            width: 320,
            height: 240,
            frames: Some(30),
            ..LoopbackConfig::default()
        },
    );
    let feed = backend.start_probe(options);
    let message = rx.recv_timeout(Duration::from_secs(30)).expect("start");
    let Message::Event(Event::GuestStarted(Ok(started))) = message else {
        panic!("expected the start: {message:?}");
    };
    assert!(Arc::ptr_eq(&started, &feed));
    let ended = backend.finish_probe().expect("a probe was running");
    assert!(ended.summary.is_some());
    assert!(backend.finish_probe().is_none(), "only once");
}
