use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use image::ImageFormat;
use wayland_server::protocol::wl_seat::WlSeat;

use super::bench::{Bench, Window, wait};
use super::fake::Fake;
use super::picture;

#[test]
fn stopping_does_not_wait_for_the_compositor() {
    let mut bench = Bench::start();
    let (release, held) = channel::<()>();
    let (started, busy) = channel();
    bench.order(move |_| {
        started.send(()).expect("started");
        let _ = held.recv();
    });
    busy.recv().expect("held");
    let shared = Arc::downgrade(&bench.shared());
    drop(bench.device.take());
    drop(release);
    assert!(shared.upgrade().is_none(), "the display may close");
}

#[test]
fn the_worker_has_ended_before_the_window_goes() {
    let mut bench = Bench::start();
    let (started, busy) = channel();
    let (go_on, still_there) = channel::<()>();
    let (answer, outlived) = channel();
    bench.shared().on_worker(move |shared| {
        started.send(()).expect("started");
        while !shared.stopped.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        let heard = still_there.recv_timeout(Duration::from_millis(100));
        answer.send(heard.is_ok()).expect("answer");
    });
    busy.recv().expect("busy");
    drop(bench.device.take());
    let _ = go_on.send(());
    assert_eq!(outlived.recv(), Ok(false));
}

#[test]
fn a_seat_that_comes_later_is_heard_once_it_is_used() {
    let bench = Bench::start();
    bench.select(vec![("text/plain", Some(b"first".to_vec()))]);
    bench.ask(|fake| {
        fake.pointer = None;
        let handle = fake.handle.clone();
        handle.create_global::<Fake, WlSeat, ()>(5, ());
    });
    bench.until(|fake| fake.pointer.is_some());
    bench.ask(|fake| fake.select(vec![("text/plain", Some(b"second".to_vec()))]));
    assert_eq!(bench.shared().read_text().as_deref(), Some("first"));
    bench.ask(|fake| fake.press(9));
    wait(|| bench.shared().read_text().as_deref() == Some("second"));
}

#[test]
fn an_offer_in_flight_at_the_stop_does_no_harm() {
    let mut bench = Bench::start();
    let worker = bench.occupy_worker();
    let offer = bench.ask(|fake| fake.offer(vec![("image/png", None)]));
    let read = |bench: &mut Bench| bench.window.roundtrip(&mut Window).expect("window");
    read(&mut bench);
    bench.shared().stopped.store(true, Ordering::Release);
    drop(worker);
    drop(bench.device.take());
    bench.ask(move |_| offer.offer("image/gif".to_owned()));
    read(&mut bench);
}

#[test]
fn a_lost_display_leaves_an_empty_clipboard() {
    let mut bench = Bench::start();
    bench.select(vec![("image/png", Some(picture(ImageFormat::Png)))]);
    let worker = bench.occupy_worker();
    bench.hang_up();
    let started = Instant::now();
    assert_eq!(bench.shared().pictures(), []);
    let given_up = started.elapsed() < Duration::from_secs(15);
    assert!(given_up, "nobody will answer");
    drop(worker);
    bench.shared().write_text("lost".into());
    assert_eq!(bench.shared().pictures(), []);
}
