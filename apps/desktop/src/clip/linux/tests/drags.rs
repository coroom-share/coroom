use std::time::Instant;

use image::ImageFormat;
use wayland_server::protocol::wl_data_device_manager::DndAction;

use super::bench::{Bench, wait};
use super::fake::{Fake, Goods};
use super::picture;
use crate::clip::DropEvent;

pub const ANSWER: [&str; 2] = ["accept image/png", "copy true"];

pub fn png() -> Goods {
    vec![("image/png", Some(picture(ImageFormat::Png)))]
}

pub fn settled(bench: &Bench) -> Vec<String> {
    bench.until(|fake| fake.said.iter().any(|said| said == "destroy"));
    bench.said()
}

#[test]
fn a_drag_shows_once_it_moves_and_hides_when_it_leaves() {
    let bench = Bench::start();
    bench.ask(|fake| {
        fake.hover(png());
        fake.device().motion(2, 3.0, 3.0);
        fake.device().leave();
    });
    assert_eq!(bench.event(), DropEvent::Entered);
    assert_eq!(bench.event(), DropEvent::Left);
    assert_eq!(settled(&bench), [&ANSWER[..], &["destroy"]].concat());
    bench.ask(|fake| {
        fake.enter(png());
        fake.device().leave();
    });
    settled(&bench);
    assert!(bench.quiet(), "a drag that never moved was never shown");
}

#[test]
fn a_moving_drag_is_answered_again_but_not_every_time() {
    let bench = Bench::start();
    let started = Instant::now();
    bench.ask(|fake| {
        fake.hover(png());
        for time in 0..2_000 {
            fake.device().motion(time, 3.0, 3.0);
        }
    });
    assert_eq!(bench.event(), DropEvent::Entered);
    let answers = || bench.ask(|fake| fake.said.len() / 2);
    wait(|| {
        bench.ask(|fake| fake.device().motion(1, 4.0, 4.0));
        answers() >= 2
    });
    assert!(answers() as u128 <= 1 + started.elapsed().as_millis() / 150);
}

#[test]
fn a_drag_without_files_or_images_is_refused() {
    let bench = Bench::start();
    bench.ask(|fake| {
        fake.hover(vec![("text/plain", Some(b"hello".to_vec()))]);
        fake.device().leave();
    });
    let refusal = ["accept nothing", "copy false", "destroy"];
    assert_eq!(settled(&bench), refusal);
    assert!(bench.quiet());
}

#[test]
fn a_copy_the_compositor_rules_out_is_taken_back() {
    let bench = Bench::start();
    bench.ask(|fake| {
        fake.verdict = Some(DndAction::None);
        fake.hover(png());
    });
    bench.until(|fake| fake.said.len() >= 4);
    let refusal = [ANSWER[0], ANSWER[1], "accept nothing", "copy true"];
    assert_eq!(bench.said(), refusal);
    bench.ask(|fake| {
        fake.verdict = Some(DndAction::Copy);
        fake.enter(png());
    });
    bench.until(|fake| fake.said.len() >= 3);
    assert_eq!(bench.said(), ["destroy", ANSWER[0], ANSWER[1]]);
}

#[test]
fn a_second_enter_ends_the_first_drag() {
    let bench = Bench::start();
    bench.ask(|fake| {
        fake.hover(png());
        fake.hover(png());
    });
    for event in [DropEvent::Entered, DropEvent::Left, DropEvent::Entered] {
        assert_eq!(bench.event(), event);
    }
    assert_eq!(settled(&bench)[2], "destroy");
}

#[test]
fn a_seat_that_goes_away_ends_its_drag() {
    let bench = Bench::start();
    bench.select(vec![("text/plain", Some(b"its text".to_vec()))]);
    bench.ask(|fake| fake.hover(png()));
    assert_eq!(bench.event(), DropEvent::Entered);
    bench.ask(|fake| {
        let seat = fake.seat.take().expect("seat");
        fake.handle.remove_global::<Fake>(seat);
    });
    assert_eq!(bench.event(), DropEvent::Left);
    wait(|| bench.shared().read_text().is_none());
}
