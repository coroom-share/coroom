use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use coroom_session::remote::SessionEvent;

use super::app::{App, Effect, EndKind, Event};
use super::screens::{home, host};
use super::settings::SoundEvent;

pub const COALESCE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Default)]
pub struct State {
    recent: Vec<(Instant, SoundEvent)>,
    members: Option<BTreeMap<u32, u64>>,
    guests: BTreeMap<u32, u64>,
    handed_over: BTreeSet<u64>,
    friend_requests: Option<BTreeSet<u64>>,
}

pub fn sound(app: &mut App, event: SoundEvent) -> Option<Effect> {
    let settings = &app.settings.notifications;
    if !settings.sound(event).is_on() || settings.volume == 0 {
        return None;
    }
    let now = app.now;
    let recent = &mut app.notify.recent;
    recent.retain(|(at, _)| now.saturating_duration_since(*at) < COALESCE);
    if recent
        .iter()
        .any(|(_, other)| other.priority() >= event.priority())
    {
        return None;
    }
    recent.push((now, event));
    Some(Effect::Sound(event))
}

pub fn on_event(app: &mut App, event: &Event) -> Vec<Effect> {
    let mut sounds = Vec::new();
    match event {
        Event::HostStarted(_) => app.notify.guests.clear(),
        Event::Host(SessionEvent::RoomCreated { .. })
            if app.host.takeover == host::Takeover::Opening =>
        {
            let users = users(app.notify.members.iter().flat_map(BTreeMap::values));
            app.notify.handed_over.extend(users);
        }
        Event::Host(SessionEvent::GuestJoined { guest, user, .. }) => {
            app.notify.guests.insert(guest.0, *user);
            if !app.notify.handed_over.remove(user) {
                sounds.push(SoundEvent::MemberJoined);
            }
        }
        Event::Host(SessionEvent::GuestLeft { guest, kicked }) => {
            let user = app.notify.guests.remove(&guest.0);
            let handing_over = app.host.handing_over || app.host.moving_to.is_some();
            if handing_over {
                app.notify.handed_over.extend(users(user.as_ref()));
            }
            if !kicked && !handing_over && !app.host.stopping {
                sounds.push(SoundEvent::MemberLeft);
            }
        }
        Event::HandedOver(Ok(_)) if app.host.room.is_some() => {
            let users = users(app.notify.guests.values());
            app.notify.handed_over.extend(users);
        }
        Event::HandedOver(Err(_)) => app.notify.handed_over.clear(),
        Event::HostEnded(_) => {
            app.notify.guests.clear();
            if app.host.moving_to.is_none() {
                app.notify.handed_over.clear();
            }
        }
        Event::GuestStarted(_) => app.notify.members = None,
        Event::Guest(SessionEvent::Members(members)) => {
            let now: BTreeMap<u32, u64> = members
                .iter()
                .filter(|member| !member.you)
                .map(|member| (member.guest, member.user))
                .collect();
            let taking_over = matches!(
                app.host.takeover,
                host::Takeover::Opening | host::Takeover::Replied(_)
            );
            if taking_over {
                app.notify.handed_over.extend(users(now.values()));
            }
            let leaving = matches!(app.host.takeover, host::Takeover::Replied(_))
                || app
                    .guest
                    .as_ref()
                    .is_some_and(|state| state.leaving || state.moving_to.is_some());
            if let Some(before) = app.notify.members.replace(now.clone())
                && !leaving
            {
                let mut joined = false;
                for (guest, user) in &now {
                    if !before.contains_key(guest) && !app.notify.handed_over.remove(user) {
                        joined = true;
                    }
                }
                if joined {
                    sounds.push(SoundEvent::MemberJoined);
                }
                if before.keys().any(|guest| !now.contains_key(guest)) {
                    sounds.push(SoundEvent::MemberLeft);
                }
            }
        }
        Event::Guest(SessionEvent::HandoffOffered) => sounds.push(SoundEvent::Invitation),
        Event::Guest(SessionEvent::MoveToRoom { code, .. }) => {
            if app.host.takeover == host::Takeover::Replied(code.clone()) {
                sounds.push(SoundEvent::BecameHost);
            } else if app
                .guest
                .as_ref()
                .is_some_and(|state| state.moving_to.is_none() && !state.leaving)
            {
                let users = users(app.notify.members.iter().flat_map(BTreeMap::values));
                app.notify.handed_over.extend(users);
            }
        }
        Event::GuestEnded(reason) => {
            let moving = app
                .guest
                .as_ref()
                .is_some_and(|state| state.moving_to.is_some());
            if !moving && app.host.room.is_none() {
                app.notify.handed_over.clear();
            }
            app.notify.members = None;
            if host_closed(app, reason.as_ref().map(|end| end.kind)) {
                sounds.push(SoundEvent::MemberLeft);
            }
        }
        Event::Invited(invitation) => {
            let asked = app.home.asked_at.contains_key(&invitation.from_user);
            sounds.push(if asked && !home::server_down(app) {
                SoundEvent::Admitted
            } else {
                SoundEvent::Invitation
            });
        }
        Event::JoinRequested { .. } if app.host.room.is_some() => {
            sounds.push(SoundEvent::JoinRequest);
        }
        Event::Friends(Ok(friends)) => {
            let now: BTreeSet<u64> = friends
                .incoming
                .iter()
                .map(|request| request.user.id)
                .collect();
            if let Some(before) = app.notify.friend_requests.replace(now.clone())
                && now.difference(&before).next().is_some()
            {
                sounds.push(SoundEvent::FriendRequest);
            }
        }
        Event::FriendRequested { from_user, .. } => match app.notify.friend_requests.as_mut() {
            Some(known) => {
                if known.insert(*from_user) {
                    sounds.push(SoundEvent::FriendRequest);
                }
            }
            None => sounds.push(SoundEvent::FriendRequest),
        },
        Event::SignedIn(_) | Event::SignedOut(_) => {
            app.notify.friend_requests = None;
            app.notify.handed_over.clear();
        }
        _ => {}
    }
    sounds
        .into_iter()
        .filter_map(|event| sound(app, event))
        .collect()
}

fn users<'a>(users: impl IntoIterator<Item = &'a u64>) -> impl Iterator<Item = u64> {
    users.into_iter().copied().filter(|user| *user != 0)
}

fn host_closed(app: &App, kind: Option<EndKind>) -> bool {
    let Some(state) = app.guest.as_ref() else {
        return false;
    };
    if state.leaving
        || state.probe
        || state.moving_to.is_some()
        || matches!(app.host.takeover, host::Takeover::Replied(_))
    {
        return false;
    }
    matches!(kind, None | Some(EndKind::RoomClosed | EndKind::Removed))
}

#[cfg(test)]
mod tests;
