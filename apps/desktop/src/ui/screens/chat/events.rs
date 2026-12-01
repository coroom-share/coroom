use super::*;

pub fn on_event(app: &mut App, event: &Event) -> Vec<Effect> {
    let now = app.now;
    match event {
        Event::GuestStarted(Ok(_)) | Event::HostStarted(Ok(_)) => {
            app.chat.reset();
            if matches!(event, Event::HostStarted(_)) {
                app.chat.room = Some(t!("chat-your-room").to_owned());
            }
        }
        Event::GuestEnded(_) | Event::HostEnded(_) => app.chat.reset(),
        Event::Guest(event) => return session_event(app, event, false),
        Event::Host(event) => return session_event(app, event, true),
        Event::GuestStats(stats) => guest_permissions(app, stats.allowed),
        Event::HostGuests(guests, ..) => {
            for status in guests {
                let id = status.guest.0;
                let before = app
                    .chat
                    .guests
                    .insert(id, (status.name.clone(), status.permissions));
                if let Some((_, before)) = before {
                    for (gave, what) in permission_changes(before, status.permissions) {
                        let key_text = if gave {
                            t!("chat-you-gave-what-a-name", what = what, name = status.name)
                        } else {
                            t!(
                                "chat-you-removed-what-a-name",
                                what = what,
                                name = status.name
                            )
                        };
                        let spans = emphasize(&key_text, &[&what]);
                        app.chat.system(now, spans);
                    }
                }
            }
        }
        Event::ChatFailed(reason) => {
            app.chat.error = Some(reason.clone());
            if let Some(pending) = app.chat.pending.take()
                && app.chat.draft.text().trim().is_empty()
            {
                app.chat.draft = text_editor::Content::with_text(pending.trim_end());
            }
        }
        _ => {}
    }
    Vec::new()
}

pub(super) fn permission_changes(before: Permissions, after: Permissions) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    if before.keyboard_mouse != after.keyboard_mouse {
        out.push((
            after.keyboard_mouse,
            if after.keyboard_mouse {
                t!("chat-keyboard-and-mouse").to_owned()
            } else {
                t!("chat-the-keyboard-and-mouse").to_owned()
            },
        ));
    }
    match (before.gamepad_slot, after.gamepad_slot) {
        (None, Some(slot)) => out.push((true, t!("chat-controller-slot", slot = slot))),
        (Some(_), None) => out.push((false, t!("chat-controller").to_owned())),
        (Some(a), Some(b)) if a != b => out.push((true, t!("chat-controller-slot", slot = b))),
        _ => {}
    }
    if before.voice != after.voice {
        out.push((after.voice, t!("chat-voice").to_owned()));
    }
    out
}

pub(super) fn guest_permissions(app: &mut App, allowed: Allowed) {
    let now = app.now;
    let before = app.chat.allowed.replace(allowed);
    let Some(before) = before else {
        return;
    };
    let host = app
        .chat
        .host_name
        .clone()
        .unwrap_or_else(|| t!("chat-the-host").to_owned());
    let to_permissions = |allowed: Allowed| Permissions {
        keyboard_mouse: allowed.keyboard_mouse,
        gamepad_slot: allowed.gamepad_slot,
        ..Permissions::VIEW_ONLY
    };
    for (gave, what) in permission_changes(to_permissions(before), to_permissions(allowed)) {
        let line = if gave {
            t!("chat-name-you-gave-what", name = host, what = what)
        } else {
            t!("chat-name-you-removed-what", name = host, what = what)
        };
        let spans = emphasize(&line, &[&what]);
        app.chat.system(now, spans);
    }
}
