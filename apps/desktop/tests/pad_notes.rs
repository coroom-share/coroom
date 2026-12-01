use coroom_desktop::remote::{guest_pad_note, host_pad_note};
use coroom_session::input::gamepad::PadNote;

const KNOWN: [PadNote; 9] = [
    PadNote::NoRawInterface,
    PadNote::NoPermission,
    PadNote::HeldElsewhere,
    PadNote::NotThisSystem,
    PadNote::RawBroke,
    PadNote::NotAGamepad,
    PadNote::NeedsKeyboardMouse,
    PadNote::HostCouldNotCreate,
    PadNote::PassthroughStopped,
];

#[test]
fn wire_texts_come_back_as_the_same_note() {
    for note in KNOWN {
        assert_eq!(PadNote::of(note.wire()), note);
        assert_eq!(PadNote::of(&format!(" {}. ", note.wire())), note);
    }
    assert_eq!(PadNote::of("whatever an older peer said"), PadNote::Unknown);
    assert_eq!(PadNote::of(""), PadNote::Unknown);
}

#[test]
fn each_note_has_its_own_sentence_on_both_sides() {
    let log = coroom_desktop::logging::log_path().display().to_string();
    let mut guest = Vec::new();
    let mut host = Vec::new();
    for note in KNOWN {
        let mine = guest_pad_note(note).expect("guest sentence");
        let theirs = host_pad_note(note).expect("host sentence");
        assert!(!mine.contains(note.wire()), "{note:?}: {mine}");
        assert!(!guest.contains(&mine), "{note:?}: {mine}");
        assert!(!host.contains(&theirs), "{note:?}: {theirs}");
        let host_failure = matches!(
            note,
            PadNote::HostCouldNotCreate | PadNote::PassthroughStopped
        );
        assert_eq!(theirs.contains(&log), host_failure, "{note:?}: {theirs}");
        guest.push(mine);
        host.push(theirs);
    }
    assert_eq!(guest_pad_note(PadNote::Unknown), None);
    assert_eq!(host_pad_note(PadNote::Unknown), None);
}
