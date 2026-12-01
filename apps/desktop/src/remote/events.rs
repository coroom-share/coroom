use super::*;

pub fn print_events(session: &RemoteSession, stderr: bool) -> thread::JoinHandle<()> {
    print_events_forwarding(session, stderr, None)
}

pub fn print_events_forwarding(
    session: &RemoteSession,
    stderr: bool,
    joined: Option<Sender<GuestId>>,
) -> thread::JoinHandle<()> {
    let events = session.events();
    thread::spawn(move || {
        while let Ok(event) = events.recv() {
            let text = describe_event(&event);
            if stderr {
                eprintln!("{text}");
            } else {
                println!("{text}");
            }
            if let (SessionEvent::GuestJoined { guest, .. }, Some(joined)) = (&event, &joined) {
                let _ = joined.send(*guest);
            }
            if matches!(event, SessionEvent::Ended(_)) {
                break;
            }
        }
    })
}

pub fn chat_line(line: &ChatLine) -> String {
    format!("[{}] {line}", crate::localtime::clock_hhmm(line.at_unix_ms))
}

pub fn describe_event(event: &SessionEvent) -> String {
    match event {
        SessionEvent::ChatMessage(line) => chat_line(line),
        SessionEvent::ChatHistory { messages } if !messages.is_empty() => {
            let mut text = format!("Chat history ({} messages):", messages.len());
            for line in messages {
                text.push_str("\n  ");
                text.push_str(&chat_line(line));
            }
            text
        }
        other => other.to_string(),
    }
}

pub fn describe_guest(status: &GuestStatus) -> String {
    let path = status
        .path
        .map_or_else(|| "not connected".to_owned(), |path| path.to_string());
    let rtt = status
        .rtt_ms
        .map_or_else(String::new, |rtt| format!(" · RTT {rtt:.1} ms"));
    let input = &status.input;
    let latency = if input.samples > 0 {
        format!(
            " · input p50 {:.1} ms, p95 {:.1} ms",
            input.p50_us as f64 / 1000.0,
            input.p95_us as f64 / 1000.0
        )
    } else {
        String::new()
    };
    if let Some(problem) = &status.gamepad_problem {
        return format!(
            "Guest {} ({}) · {path}{rtt} · {} · THEIR GAMEPAD DOES NOT WORK: it could not be created on this computer: {problem}",
            status.guest.0,
            status.name,
            permissions_label(&status.permissions),
        );
    }
    let pad = status.gamepad.as_ref().map_or_else(String::new, |pad| {
        let mode = match (&pad.note, pad.raw) {
            (_, true) => "as is".to_owned(),
            (Some(note), false) => format!("converted: {note}"),
            (None, false) => "converted".to_owned(),
        };
        format!(
            " · gamepad {} ({:04x}:{:04x}, {mode})",
            pad.name, pad.vendor, pad.product
        )
    });
    format!(
        "Guest {} ({}) · {path}{rtt} · {}{pad} · {} events applied, {} dropped{latency}{}",
        status.guest.0,
        status.name,
        permissions_label(&status.permissions),
        input.applied,
        input.dropped,
        if status.input_key {
            ""
        } else {
            " · NO input key"
        }
    )
}
