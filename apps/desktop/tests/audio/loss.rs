use std::net::SocketAddr;
use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::latency::{AudioCounters, AudioTrack, LatencySummary};
use coroom_testkit::timing_assert;
use coroom_transport::lossy::{LossyConfig, UdpLossy};

use crate::common::TestServer;
use crate::peers::{allow_voice, guest, host, tape};
use crate::support::*;

fn counters(summary: &LatencySummary, track: AudioTrack) -> Option<AudioCounters> {
    summary
        .audio
        .as_ref()
        .and_then(|audio| audio.track(track))
        .map(|track| track.counters)
}

#[test]
fn c_lossy_link_conceals_audio_losses() {
    let _serial = serial();
    let server = TestServer::start();
    let port = std::net::UdpSocket::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .expect("free port")
        .port();
    let host_addr: SocketAddr = (std::net::Ipv4Addr::LOCALHOST, port).into();
    let proxy = server
        .runtime
        .block_on(UdpLossy::start(host_addr, LossyConfig::contract()))
        .expect("proxy");
    let mut host_config = server.config();
    host_config.bind = Some(host_addr);
    host_config.advertise_candidates = Some(vec![proxy.addr()]);
    let mut host = host(host_config, true, None, true);
    let code = room_code(&host.session);
    let mut guest_config = server.config();
    guest_config.advertise_candidates = Some(Vec::new());
    let mut guest = guest(guest_config, &code, None, Some(GUEST_VOICE_HZ));
    allow_voice(&mut host.session, 1, true);
    let started = Instant::now();
    poll_until(
        "concealed and recovered losses",
        WAIT,
        Duration::from_millis(250),
        || {
            let game = counters(&guest.session.summary(), AudioTrack::Game);
            let voice = counters(&host.session.summary(), AudioTrack::Voice);
            started.elapsed() >= Duration::from_secs(3)
                && proxy.stats().dropped() > 0
                && game.is_some_and(|game| game.concealed > 0)
                && voice.is_some_and(|voice| {
                    voice.concealed > 0 && voice.recovered_fec + voice.recovered_dred > 0
                })
        },
    );
    let guest_summary = guest.session.summary();
    let host_summary = host.session.summary();
    println!(
        "proxy: {} forwarded, {} lost",
        proxy.stats().forwarded(),
        proxy.stats().dropped()
    );
    print_audio("guest", &guest_summary);
    print_audio("host", &host_summary);
    assert!(proxy.stats().dropped() > 0, "the proxy lost datagrams");
    let game = counters(&guest_summary, AudioTrack::Game).expect("game");
    let voice = counters(&host_summary, AudioTrack::Voice).expect("voice");
    println!(
        "game: loss {:.1} %, {} concealed, longest run {} frames; voice: loss {:.1} %, {} \
         concealed ({} FEC, {} DRED), longest run {} frames",
        game.loss_percent(),
        game.concealed,
        game.max_gap_frames,
        voice.loss_percent(),
        voice.concealed,
        voice.recovered_fec,
        voice.recovered_dred,
        voice.max_gap_frames
    );
    assert!(
        game.concealed > 0 && voice.concealed > 0,
        "there were losses to conceal"
    );
    assert!(
        voice.recovered_fec + voice.recovered_dred > 0,
        "in-band FEC or DRED recovered voice frames"
    );
    timing_assert!(
        game.max_gap_frames <= 6,
        "run of {} frames in the game: {game:?}",
        game.max_gap_frames
    );
    timing_assert!(
        voice.max_gap_frames <= 6,
        "run of {} frames in the voice: {voice:?}",
        voice.max_gap_frames
    );
    let silence = tape(&guest.speaker).longest_silence(SILENCE_DBFS, true);
    timing_assert!(silence <= 6, "silence of {silence} frames in the game");
    guest.session.close();
    host.session.close();
    drop(server);
}
