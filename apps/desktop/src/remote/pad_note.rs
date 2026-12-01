use coroom_session::input::gamepad::PadNote;

pub fn guest_pad_note(note: PadNote) -> Option<String> {
    let text = match note {
        PadNote::NoRawInterface => t!("room-pad-note-no-raw-interface"),
        PadNote::NoPermission => t!("room-pad-note-no-permission"),
        PadNote::HeldElsewhere => t!("room-pad-note-held-elsewhere"),
        PadNote::NotThisSystem => t!("room-pad-note-not-this-system"),
        PadNote::RawBroke => t!("room-pad-note-raw-broke"),
        PadNote::NotAGamepad => t!("room-pad-note-not-a-gamepad"),
        PadNote::NeedsKeyboardMouse => t!("room-pad-note-needs-keyboard-mouse"),
        PadNote::HostCouldNotCreate => t!("room-pad-note-host-could-not-create"),
        PadNote::PassthroughStopped => t!("room-pad-note-passthrough-stopped"),
        PadNote::Unknown => return None,
    };
    Some(text.to_owned())
}

pub fn host_pad_note(note: PadNote) -> Option<String> {
    let path = || crate::logging::log_path().display().to_string();
    let text = match note {
        PadNote::NoRawInterface => t!("host-pad-note-no-raw-interface"),
        PadNote::NoPermission => t!("host-pad-note-no-permission"),
        PadNote::HeldElsewhere => t!("host-pad-note-held-elsewhere"),
        PadNote::NotThisSystem => t!("host-pad-note-not-this-system"),
        PadNote::RawBroke => t!("host-pad-note-raw-broke"),
        PadNote::NotAGamepad => t!("host-pad-note-not-a-gamepad"),
        PadNote::NeedsKeyboardMouse => t!("host-pad-note-needs-keyboard-mouse"),
        PadNote::HostCouldNotCreate => {
            return Some(t!("host-pad-note-host-could-not-create", path = path()));
        }
        PadNote::PassthroughStopped => {
            return Some(t!("host-pad-note-passthrough-stopped", path = path()));
        }
        PadNote::Unknown => return None,
    };
    Some(text.to_owned())
}
