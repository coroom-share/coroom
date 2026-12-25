use image::ImageFormat;
use wayland_server::protocol::wl_data_device_manager::DndAction;

use super::bench::Bench;
use super::drags::{ANSWER, png, settled};
use super::fake::Fake;
use super::{picture, uri};
use crate::clip::{DropEvent, Offered};

fn dropped(bench: &Bench, setting: fn(&mut Fake)) -> (Vec<Offered>, Vec<String>) {
    bench.ask(move |fake| {
        setting(fake);
        fake.hover(png());
    });
    assert_eq!(bench.event(), DropEvent::Entered);
    bench.until(|fake| fake.said.len() >= ANSWER.len());
    bench.ask(|fake| fake.device().drop());
    assert_eq!(bench.event(), DropEvent::Left);
    let DropEvent::Dropped(offered) = bench.event() else {
        panic!("nothing dropped");
    };
    (offered, settled(bench))
}

#[test]
fn a_drop_is_read_answered_again_and_finished() {
    let (offered, said) = dropped(&Bench::start(), |_| {});
    assert_eq!(offered, [Offered::Encoded(picture(ImageFormat::Png))]);
    let end = ["finish", "destroy"];
    let order = [&ANSWER[..], &["receive image/png"], &ANSWER, &end].concat();
    assert_eq!(said, order);
}

#[test]
fn without_a_verdict_a_drop_is_read_but_never_finished() {
    let (offered, said) = dropped(&Bench::start(), |fake| fake.verdict = None);
    assert_eq!(offered.len(), 1);
    let order = [&ANSWER[..], &["receive image/png", "destroy"]].concat();
    assert_eq!(said, order);
}

#[test]
fn a_source_that_knows_no_actions_is_finished_too() {
    let (_, said) = dropped(&Bench::start(), |fake| {
        fake.negotiates = false;
        fake.verdict = None;
    });
    assert_eq!(said[said.len() - 2..], ["finish", "destroy"]);
}

#[test]
fn a_drop_nobody_can_take_is_only_let_go() {
    let bench = Bench::start();
    bench.ask(|fake| {
        fake.verdict = Some(DndAction::None);
        fake.enter(png());
    });
    bench.until(|fake| fake.said.len() >= 4);
    bench.ask(|fake| fake.device().drop());
    assert_eq!(settled(&bench)[4..], ["destroy"]);
    assert!(bench.quiet());
}

#[test]
fn a_leave_after_the_drop_changes_nothing() {
    let bench = Bench::start();
    bench.ask(|fake| {
        fake.hover(png());
        fake.device().drop();
        fake.device().leave();
    });
    assert_eq!(bench.event(), DropEvent::Entered);
    assert_eq!(bench.event(), DropEvent::Left);
    assert!(matches!(bench.event(), DropEvent::Dropped(offered) if offered.len() == 1));
    settled(&bench);
    bench.ask(|fake| fake.device().drop());
    bench.ask(|fake| fake.hover(png()));
    assert_eq!(bench.event(), DropEvent::Entered, "a late drop is ignored");
}

#[test]
fn every_dropped_file_is_named_even_when_it_cannot_be_opened() {
    let bench = Bench::start();
    let folder = tempfile::tempdir().expect("folder");
    let (notes, gone) = (folder.path().join("a.txt"), folder.path().join("gone.png"));
    std::fs::write(&notes, "notes").expect("notes");
    let endless = uri(std::path::Path::new("/dev/zero"));
    let list = format!("{}{endless}{}", uri(&gone), uri(&notes)).into_bytes();
    bench.ask(move |fake| {
        fake.enter(vec![("image/png", None), ("text/uri-list", Some(list))]);
        fake.device().drop();
    });
    let files = [gone, notes].map(Offered::File);
    assert_eq!(bench.event(), DropEvent::Dropped(files.into()));
    let said = settled(&bench);
    assert_eq!(said[0], "accept text/uri-list");
    assert!(!said.contains(&"receive image/png".to_owned()), "{said:?}");
}
