use super::*;

fn room(failed: bool) -> Option<Room<'static>> {
    Some(Room {
        capture: None,
        failed,
    })
}

#[test]
fn the_reader_reports_only_changes() {
    let mut reader = Reader::default();
    let choice = PadChoice::default();
    assert_eq!(reader.sync(None, false, &choice), None, "nothing wanted");
    let unreadable = Snapshot {
        seen: Vec::new(),
        unreadable: true,
    };
    assert_eq!(
        reader.sync(room(true), true, &choice),
        Some(Some(unreadable))
    );
    assert_eq!(reader.sync(room(true), true, &choice), None, "unchanged");
    assert_eq!(reader.sync(room(false), true, &choice), Some(None));
    assert_eq!(reader.sync(None, false, &choice), None);
}
