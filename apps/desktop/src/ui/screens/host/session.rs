use super::*;

pub(super) fn session_event(app: &mut App, event: SessionEvent) -> Vec<Effect> {
    let mut effects = Vec::new();
    if app.host.room.is_none() {
        return effects;
    }
    match event {
        SessionEvent::RoomCreated { code, fingerprint } => {
            if let Some(room) = app.host.room.as_mut() {
                room.code = Some(code.clone());
                room.fingerprint = fingerprint;
                app.host.motion.code_at = Some(app.now);
            }
            let shared = app.host.shared.clone();
            on_shared(app, shared.as_ref());
            effects.extend(invite_marked(app));
            if app.host.takeover == Takeover::Opening {
                app.host.takeover = Takeover::Replied(code.clone());
                effects.push(Effect::ReplyHandoff(Some(code)));
            }
        }
        SessionEvent::HandoffReply { guest, code } => handoff_reply(app, guest, code, &mut effects),
        SessionEvent::GuestJoined {
            user,
            name,
            fingerprint,
            safety_number,
            permissions,
            ..
        } => {
            dismiss_join_request(app, user);
            app.settings.remember_peer(KnownPeer {
                name: name.clone(),
                fingerprint,
                safety_number: safety_number.to_string(),
            });
            effects.extend(app.settings_changed());
            app.toast(
                Tone::Info,
                t!(
                    "host-name-has-joined-in-room",
                    name = name,
                    valor = crate::ui::grants::permissions(&permissions)
                ),
            );
        }
        SessionEvent::GuestLeft { guest, kicked } => guest_left(app, guest, kicked, &mut effects),
        SessionEvent::VideoCodec { codec, detail } => {
            if let Some(room) = app.host.room.as_mut() {
                let encoder = detail
                    .trim()
                    .strip_prefix("encodes")
                    .unwrap_or(detail.trim());
                room.codec = Some(t!("host-codec-by", codec = codec, encoder = encoder.trim()));
            }
        }
        SessionEvent::RelayUnavailable(message) => {
            if let Some(room) = app.host.room.as_mut() {
                room.relay = Some(crate::remote::relay_text(&message));
            }
        }
        SessionEvent::Warning(warning) => {
            app.toast(Tone::Warning, crate::remote::warning_text(&warning));
        }
        SessionEvent::Audio(issue) => app.toast(Tone::Warning, settings::audio_issue_text(&issue)),
        SessionEvent::SourceLost if app.host.room.is_some() && app.host.switching.is_none() => {
            app.host.mode = ShareMode::Nothing;
            app.host.target = None;
            app.host.picked = None;
            set_changing(app, false);
            app.toast(Tone::Info, t!("host-it-shared-closed"));
            effects.extend(apply_source(app));
        }
        SessionEvent::Trouble { trouble, active } => on_trouble(app, &trouble, active),
        _ => {}
    }
    effects
}

pub(super) fn invite_marked(app: &mut App) -> Vec<Effect> {
    let marked = std::mem::take(&mut app.host.invite);
    let Some(friends) = app.friends.loaded() else {
        return Vec::new();
    };
    let invited: Vec<_> = friends
        .friends
        .iter()
        .filter(|friend| friend.online && marked.contains(&friend.id))
        .map(|friend| (friend.id, friend.display_name.clone()))
        .collect();
    if invited.is_empty() {
        return Vec::new();
    }
    let names: Vec<String> = invited.iter().map(|(_, name)| name.clone()).collect();
    app.toast(
        Tone::Info,
        t!("host-invitation-sent", names = join_names(&names)),
    );
    invited
        .into_iter()
        .map(|(user, _)| Effect::Invite(user))
        .collect()
}

pub(super) fn marked_count(app: &App) -> usize {
    app.friends.loaded().map_or(0, |friends| {
        friends
            .friends
            .iter()
            .filter(|friend| friend.online && app.host.invite.contains(&friend.id))
            .count()
    })
}

pub(super) fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => t!("host-and-last", valor = rest.join(", "), last = last),
    }
}
