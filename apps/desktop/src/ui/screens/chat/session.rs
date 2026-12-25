use super::*;

pub(super) fn session_event(app: &mut App, event: &SessionEvent, host: bool) -> Vec<Effect> {
    let now = app.now;
    let chat = &mut app.chat;
    match event {
        SessionEvent::Joined { host_name, .. } => {
            chat.host_name = Some(host_name.clone());
            chat.room = Some(t!("chat-room-name", name = host_name));
        }
        SessionEvent::RoomCreated { .. } | SessionEvent::EpochChanged { .. } => chat.ready = true,
        SessionEvent::ChatHistory { messages } => {
            chat.ready = true;
            chat.entries
                .retain(|entry| matches!(entry, Entry::System { .. }));
            chat.pictures.history(messages);
            for line in messages {
                chat.message(now, line.clone());
            }
            chat.entries.sort_by_key(Entry::at_unix_ms);
            chat.requeue_outgoing();
        }
        SessionEvent::ChatMessage(line) => {
            chat.ready = true;
            chat.pictures.arrived(line, true);
            chat.message(now, line.clone());
            chat.settle();
            if line.own {
                if line.image.is_none() {
                    chat.pending = None;
                }
                return Vec::new();
            }
            return arrived(app, line);
        }
        SessionEvent::ChatCleared => {
            chat.entries.clear();
            chat.bubbles.clear();
            chat.pictures.cleared();
            chat.unread = 0;
            let text = if host {
                t!("chat-you-cleared-chat").to_owned()
            } else {
                t!("chat-host-empty-chat").to_owned()
            };
            chat.system(now, vec![(text, false)]);
        }
        SessionEvent::ChatImage { id, state } => {
            let failed = chat.pictures.state(*id, state);
            chat.settle();
            if failed {
                tell_unsent(app);
            }
        }
        SessionEvent::ChatRejected { reason } => {
            chat.system(now, vec![(reason.clone(), false)]);
        }
        SessionEvent::Members(members) => {
            if !chat.joined {
                chat.joined = true;
                chat.system(now, vec![(t!("chat-you-joined-a-room").to_owned(), false)]);
            } else {
                let had = |list: &[RoomMember], member: &RoomMember| {
                    list.iter().any(|other| other.guest == member.guest)
                };
                let before = std::mem::take(&mut chat.members);
                for member in members.iter().filter(|m| !m.you && !had(&before, m)) {
                    let line = t!("chat-name-joined-a-room", name = member.name);
                    chat.system(now, emphasize(&line, &[&member.name]));
                }
                for member in before.iter().filter(|m| !m.you && !had(members, m)) {
                    let line = t!("chat-name-left-room", name = member.name);
                    chat.system(now, emphasize(&line, &[&member.name]));
                }
            }
            chat.members = members.clone();
        }
        SessionEvent::GuestJoined {
            guest,
            name,
            permissions,
            ..
        } => {
            chat.guests.insert(guest.0, (name.clone(), *permissions));
            let line = t!("chat-name-joined-a-room", name = name);
            chat.system(now, emphasize(&line, &[name]));
        }
        SessionEvent::GuestLeft { guest, kicked } => {
            if let Some((name, _)) = chat.guests.remove(&guest.0) {
                let line = if *kicked {
                    t!("chat-you-kicked-a-name", name = name)
                } else {
                    t!("chat-name-left-room", name = name)
                };
                chat.system(now, emphasize(&line, &[&name]));
            }
        }
        _ => {}
    }
    Vec::new()
}

pub(super) fn arrived(app: &mut App, line: &ChatLine) -> Vec<Effect> {
    let now = app.now;
    let seen = visible(app);
    let room = app.settings.room.clone();
    let chat = &mut app.chat;
    let mut effects = Vec::new();
    if !seen {
        chat.unread += 1;
        if room.chat_bubbles {
            chat.bubbles.push(Bubble {
                line: line.clone(),
                at: now,
            });
        }
    }
    if !chat.window_focused && room.chat_notifications {
        let name = author_name(line, None);
        let title = match &chat.room {
            Some(room) => t!("chat-notification-title", name = name, room = room),
            None => name,
        };
        effects.push(Effect::ChatNotify {
            title,
            body: summary(line, 200),
        });
    }
    if (!seen || !chat.window_focused)
        && chat
            .last_sound
            .is_none_or(|at| now.duration_since(at) >= SOUND_GAP)
    {
        chat.last_sound = Some(now);
        effects.extend(notify::sound(app, SoundEvent::ChatMessage));
    }
    effects
}

pub(super) fn summary(line: &ChatLine, max: usize) -> String {
    if line.text.is_empty() && line.image.is_some() {
        return t!("chat-image-name").to_owned();
    }
    ui::ellipsize(&line.text, max).into_owned()
}

pub(super) fn author_name(line: &ChatLine, you: Option<&str>) -> String {
    if line.own
        && let Some(you) = you
    {
        return you.to_owned();
    }
    if line.author.name.is_empty() {
        t!("chat-host").to_owned()
    } else {
        line.author.name.clone()
    }
}
