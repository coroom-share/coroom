use std::collections::HashSet;

use coroom_desktop::check::{check_frame, run, units};
use coroom_desktop::ui::shots::SIZE;

#[test]
fn units_are_named_once() {
    let names: HashSet<_> = units().iter().collect();
    assert_eq!(names.len(), units().len());
    assert!(units().contains(&"host"));
}

#[test]
fn a_check_needs_a_known_unit() {
    let err = run(&[], None).expect_err("no unit");
    assert!(err.contains("name at least one unit"), "{err}");
    let err = run(&["hots".to_owned()], None).expect_err("unknown unit");
    assert!(err.contains("unknown unit 'hots'"), "{err}");
    let err = run(&["*".to_owned()], None).expect_err("no patterns");
    assert!(err.contains("unknown unit"), "{err}");
}

#[test]
fn an_empty_or_wrong_sized_frame_fails() {
    let (width, height) = SIZE;
    let blank = vec![255; (width * height * 4) as usize];
    assert!(check_frame(width, height, &blank).is_err_and(|err| err.contains("looks empty")));
    assert!(check_frame(10, 10, &[0; 400]).is_err_and(|err| err.contains("window size")));
}

#[test]
fn a_unit_draws_every_scene_in_light_and_dark() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let lines = run(&["account".to_owned()], Some(dir.path())).expect("account unit");
    assert_eq!(lines, ["account: 2 scenes drawn"]);
    assert_eq!(std::fs::read_dir(dir.path()).expect("shots").count(), 2);
}
