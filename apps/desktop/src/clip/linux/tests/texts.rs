use std::io::Read;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use wayland_server::protocol::wl_data_source::WlDataSource;
use wayland_server::protocol::wl_keyboard::KeyState;

use super::bench::{Bench, wait};
use super::fake::Fake;

fn read(bench: &Bench, source: fn(&Fake) -> &WlDataSource) -> String {
    let (mut reader, writer) = std::io::pipe().expect("pipe");
    rustix::io::ioctl_fionbio(&writer, true).expect("impatient like an X11 reader");
    bench.ask(move |fake| {
        source(fake).send("text/plain;charset=utf-8".to_owned(), writer.as_fd());
        fake.handle.flush_clients().expect("sent");
    });
    let mut text = String::new();
    reader.read_to_string(&mut text).expect("text");
    text
}

#[test]
fn copied_text_carries_the_latest_serial() {
    let bench = Bench::start();
    bench.ask(|fake| fake.press(41));
    bench.ask(|fake| {
        let keyboard = fake.keyboard.as_ref().expect("keyboard");
        keyboard.key(42, 0, 46, KeyState::Pressed);
    });
    wait(|| super::super::lock(&bench.shared().seats)[0].serial == 42);
    bench.shared().write_text("Ana y Bea ñ".into());
    bench.until(|fake| !fake.sources.is_empty());
    let said = bench.said();
    let offers = [
        "offer text/plain;charset=utf-8",
        "offer UTF8_STRING",
        "offer text/plain",
        "selection 42",
    ];
    assert_eq!(said, offers);
    assert_eq!(read(&bench, |fake| &fake.sources[0]), "Ana y Bea ñ");
}

#[test]
fn a_second_copy_replaces_the_first() {
    let bench = Bench::start();
    bench.ask(|fake| fake.press(1));
    wait(|| super::super::lock(&bench.shared().seats)[0].serial == 1);
    bench.shared().write_text("first".into());
    bench.until(|fake| !fake.sources.is_empty());
    bench.ask(|fake| fake.press(2));
    wait(|| super::super::lock(&bench.shared().seats)[0].serial == 2);
    bench.shared().write_text("second".into());
    bench.until(|fake| fake.said.iter().any(|said| said == "source destroyed"));
    assert_eq!(read(&bench, |fake| &fake.sources[1]), "second");
}

#[test]
fn a_second_copy_with_the_same_key_press_still_counts() {
    let bench = Bench::start();
    bench.shared().write_text("first".into());
    bench.shared().write_text("second".into());
    bench.until(|fake| {
        fake.said
            .iter()
            .filter(|said| *said == "selection 0")
            .count()
            == 2
    });
    assert_eq!(
        bench.ask(|fake| fake.sources.len()),
        1,
        "the second is refused"
    );
    assert_eq!(read(&bench, |fake| &fake.sources[0]), "second");
}

#[test]
fn a_silent_program_holds_a_text_field_only_briefly() {
    let bench = Bench::start();
    bench.select(vec![("text/plain", None)]);
    let started = Instant::now();
    assert_eq!(bench.shared().read_text(), None);
    let waited = started.elapsed();
    assert!(waited < Duration::from_secs(15), "{waited:?}");
}

#[test]
fn long_text_arrives_whole() {
    let bench = Bench::start();
    let text = "coroom ".repeat(100_000);
    bench.shared().write_text(text.clone());
    bench.until(|fake| !fake.sources.is_empty());
    assert_eq!(read(&bench, |fake| &fake.sources[0]), text);
}
