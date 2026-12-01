use super::*;

fn none(_: Instant) -> Option<Instant> {
    None
}

#[test]
fn the_monitor_sets_the_pace() {
    let now = Instant::now();
    let period = FrameClock::period(Some(144_000)).expect("period");
    assert!((period.as_secs_f64() - 1.0 / 144.0).abs() < 1e-9);
    assert_eq!(FrameClock::period(Some(0)), None);
    assert_eq!(FrameClock::period(None), None);
    let clock = FrameClock::Monitor(Some(period));
    assert_eq!(
        next_frame(clock, now, now, None, none),
        NextFrame::At(now + period)
    );
    let late = now + period * 3;
    assert_eq!(
        next_frame(clock, late, now, None, none),
        NextFrame::At(late)
    );
}

#[test]
fn nothing_is_assumed_without_a_clock() {
    let now = Instant::now();
    assert_eq!(
        next_frame(FrameClock::Monitor(None), now, now, None, none),
        NextFrame::Never
    );
    assert_eq!(
        next_frame(FrameClock::Desktop, now, now, None, none),
        NextFrame::Never
    );
    let vblank = now + Duration::from_millis(3);
    assert_eq!(
        next_frame(FrameClock::Desktop, now, now, None, |_| Some(vblank)),
        NextFrame::At(vblank)
    );
    assert_eq!(
        next_frame(FrameClock::Compositor, now, now, None, none),
        NextFrame::Request
    );
}

#[test]
fn with_video_the_ui_rides_its_frames() {
    let now = Instant::now();
    let interval = Duration::from_micros(16_667);
    for clock in [
        FrameClock::Compositor,
        FrameClock::Desktop,
        FrameClock::Monitor(None),
    ] {
        assert_eq!(
            next_frame(clock, now, now, Some(interval), none),
            NextFrame::WithVideo {
                fallback: now + interval * 2
            }
        );
    }
}

#[test]
fn the_next_vblank_follows_the_desktop_clock() {
    assert_eq!(vblank_ahead(1_000, 1_250, 100), Some(250));
    assert_eq!(vblank_ahead(1_000, 900, 100), Some(100), "exactly on one");
    assert_eq!(vblank_ahead(1_030, 900, 100), Some(70));
    assert_eq!(vblank_ahead(1_000, 900, 0), None);
}

#[test]
fn draw_times_keep_a_window() {
    let mut times = DrawTimes::default();
    assert_eq!(times.p50_p95(), None);
    for us in 1..=100 {
        times.record(Duration::from_micros(us));
    }
    assert_eq!(times.p50_p95(), Some((50, 95)));
    for _ in 0..DrawTimes::WINDOW {
        times.record(Duration::from_micros(7));
    }
    assert_eq!(times.len(), DrawTimes::WINDOW);
    assert_eq!(times.p50_p95(), Some((7, 7)));
}
