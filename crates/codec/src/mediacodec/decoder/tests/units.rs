use std::time::{Duration, Instant};

use crate::StreamHint;
use crate::mediacodec::decoder::pts::{Pending, PtsBook, next_pts};
use crate::mediacodec::decoder::wait::{Phase, WaitPolicy};
use crate::mediacodec::decoder::{
    OUTPUT_WAIT_LIMIT, OutputFormat, PENDING_LIMIT, PIPELINE_EVIDENCE,
};

#[test]
fn output_formats_report_the_visible_size() {
    let format = OutputFormat {
        width: Some(1920),
        height: Some(1088),
        crop: Some((0, 0, 1919, 1079)),
    };
    assert_eq!(format.visible_size(), Some((1920, 1080)));
    let uncropped = OutputFormat {
        crop: None,
        ..format
    };
    assert_eq!(uncropped.visible_size(), Some((1920, 1088)));
    let broken = OutputFormat {
        width: None,
        height: None,
        crop: Some((10, 10, 0, 0)),
    };
    assert_eq!(broken.visible_size(), None);
}

#[test]
fn timestamps_always_grow() {
    let origin = Instant::now();
    assert_eq!(next_pts(origin, origin, None), 0);
    assert_eq!(next_pts(origin, origin, Some(0)), 1);
    let later = origin + Duration::from_millis(16);
    assert_eq!(next_pts(origin, later, Some(5)), 16_000);
    assert_eq!(next_pts(origin, origin, Some(u64::MAX)), u64::MAX);
}

#[test]
fn the_book_forgets_what_the_decoder_dropped() {
    let at = Instant::now();
    let mut book = PtsBook::default();
    for pts in [10, 20, 30] {
        book.push(Pending {
            pts_us: pts,
            frame_id: pts / 10,
            queued_at: at,
            keyframe: false,
        });
    }
    assert_eq!(book.take(20).map(|p| p.frame_id), Some(2), "10 was lost");
    assert_eq!(book.take(25), None);
    assert_eq!(book.len(), 1);
    for pts in 0..(PENDING_LIMIT as u64 + 10) {
        book.push(Pending {
            pts_us: 100 + pts,
            frame_id: pts,
            queued_at: at,
            keyframe: false,
        });
    }
    assert_eq!(book.len(), PENDING_LIMIT);
}

#[test]
fn the_wait_follows_what_was_measured() {
    let start = Instant::now();
    let ms = Duration::from_millis;
    let mut policy = WaitPolicy::new(None);
    assert_eq!(policy.output_wait(false, start, start), OUTPUT_WAIT_LIMIT);
    assert_eq!(policy.output_wait(true, start, start), OUTPUT_WAIT_LIMIT);
    let hinted = WaitPolicy::new(Some(StreamHint {
        width: 1920,
        height: 1080,
        fps: 60,
    }));
    assert_eq!(
        hinted.output_wait(false, start, start + ms(2)),
        Duration::from_secs(1) / 60 - ms(2)
    );
    let mut at = start;
    for _ in 0..5 {
        policy.note_arrival(at);
        at += ms(8);
    }
    assert_eq!(policy.interval(), Some(ms(8)));
    let arrival = at;
    assert_eq!(policy.output_wait(false, arrival, arrival + ms(1)), ms(7));
    assert_eq!(
        policy.output_wait(false, arrival, arrival + ms(9)),
        Duration::ZERO,
        "the next one is already due"
    );
    let key = Pending {
        pts_us: 1,
        frame_id: 1,
        queued_at: arrival,
        keyframe: true,
    };
    policy.note_output(&key, Phase::AfterQueue, true, arrival + ms(20));
    assert_eq!(policy.output_wait(true, arrival, arrival + ms(1)), ms(19));
    assert_eq!(policy.output_wait(false, arrival, arrival + ms(1)), ms(7));
    let normal = Pending {
        keyframe: false,
        ..key
    };
    for _ in 0..PIPELINE_EVIDENCE {
        assert!(!policy.pipelined());
        policy.note_output(&normal, Phase::AfterQueue, false, arrival);
    }
    assert!(policy.pipelined());
    assert_eq!(policy.output_wait(true, arrival, arrival), Duration::ZERO);
    policy.note_output(&normal, Phase::BeforeQueue, false, arrival);
    assert!(!policy.pipelined());
}
