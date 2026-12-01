use coroom_session::Session;
use coroom_session::latency::{AudioTrack, LatencySummary};
use coroom_testkit::timing_assert;

use crate::common::{self, TestServer};
use crate::peers::{Guest, guest, host, tape};
use crate::support::*;

pub fn check_game_audio(guest: &Guest, summary: &LatencySummary, seconds: u64) {
    let audio = audio(summary);
    let game = audio
        .track(AudioTrack::Game)
        .unwrap_or_else(|| panic!("no game audio:\n{summary}"));
    let recording = tape(&guest.speaker);
    let silence = recording.longest_silence(SILENCE_DBFS, true);
    println!(
        "game: {} frames played, longest run without a packet {} frames, longest recorded \
         silence {silence} frames",
        game.counters.played, game.counters.max_gap_frames
    );
    let played = 80 * seconds;
    assert!(game.counters.played > 100, "the game plays: {game:?}");
    timing_assert!(
        game.counters.played > played,
        "{} frames played in {seconds} s (bound {played}): {game:?}",
        game.counters.played
    );
    timing_assert!(silence <= 1, "gap of {silence} frames in the recording");
    let max_run = (3.0 * common::load_factor()).ceil() as u32;
    timing_assert!(
        game.counters.max_gap_frames <= max_run,
        "run of {} frames without a packet (bound {max_run}): {game:?}",
        game.counters.max_gap_frames
    );
    let heard = tone_level(&recording, GAME_HZ, seconds as f64);
    assert!(heard > 0.15, "the tone plays: {heard:.3}");
    let tail_level = tone_level(&recording, GAME_HZ, 2.0);
    timing_assert!(
        tail_level > 0.15,
        "the tone drops to {tail_level:.3} in the last 2 s: {game:?}"
    );
    let total = game.total;
    let (p50, p95) = (total.p50_us as f64 / 1000.0, total.p95_us as f64 / 1000.0);
    println!(
        "game: capture -> plays p50 {p50:.1} ms, p95 {p95:.1} ms ({} frames)",
        total.samples
    );
    assert!(total.samples > 0, "no frame played: {total:?}");
    timing_assert!(
        total.samples > 100,
        "only {} frames measured: {total:?}",
        total.samples
    );
    let load = common::load_factor();
    timing_assert!(
        p50 < 40.0 * load,
        "capture -> plays p50 {p50:.1} ms (bound {:.1} ms)",
        40.0 * load
    );
    if game.counters.max_gap_frames <= 1 {
        timing_assert!(
            p95 < 50.0 * load,
            "capture -> plays p95 {p95:.1} ms (bound {:.1} ms)",
            50.0 * load
        );
    }
    let av = audio.av.unwrap_or_else(|| panic!("no |A-V|:\n{audio}"));
    println!(
        "|A-V|: p50 {:.1} ms, p95 {:.1} ms ({} samples), adjustment {} ms",
        av.p50_ms, av.p95_ms, av.samples, av.adjust_ms
    );
    assert!(av.samples > 0, "no |A-V| samples: {av:?}");
    timing_assert!(
        av.samples > 100,
        "only {} |A-V| samples: {av:?}",
        av.samples
    );
    let reference = if cfg!(windows) { 60.0 } else { 40.0 };
    let bound = reference * common::load_factor();
    timing_assert!(
        av.p95_ms < bound,
        "|A-V| p95 {:.1} ms (bound {bound:.1} ms)",
        av.p95_ms
    );
}

#[test]
fn a_game_audio_plays_in_sync_without_gaps() {
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let mut host = host(server.config(), true, None, false);
    let code = room_code(&host.session);
    let frames = u64::from(FPS) * GAME_SECONDS;
    let mut guest = guest(server.config(), &code, Some(frames), None);
    assert!(guest.session.wait(LIMIT), "{}", guest.session.summary());
    assert_eq!(guest.session.end_reason(), None);
    let summary = guest.session.summary();
    guest.session.close();
    print_audio("guest", &summary);
    check_game_audio(&guest, &summary, GAME_SECONDS);
    host.session.close();
    let host_summary = host.session.summary();
    print_audio("host", &host_summary);
    let sent = audio(&host_summary)
        .track(AudioTrack::Game)
        .map_or(0, |game| game.counters.sent);
    assert!(sent > 0, "the host sends the game\n{host_summary}");
    timing_assert!(
        sent > 80 * GAME_SECONDS,
        "{sent} game frames sent in {GAME_SECONDS} s"
    );
    drop(server);
}
