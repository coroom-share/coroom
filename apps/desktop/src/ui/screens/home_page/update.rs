use super::*;

pub fn clean_code(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .take(ROOM_CODE_LEN)
        .collect()
}

pub fn server_down(app: &App) -> bool {
    app.server_status.online == Some(false)
}

pub(crate) fn can_ask(app: &App) -> bool {
    !app.host.is_open() && app.guest.is_none()
}

pub(super) fn friend_name(app: &App, user: u64) -> String {
    app.friends
        .loaded()
        .and_then(|friends| friends.friends.iter().find(|f| f.id == user))
        .map(|friend| friend.display_name.clone())
        .unwrap_or_else(|| t!("home-your-friend").to_owned())
}

pub fn take_asked(app: &mut App, user: u64) -> bool {
    app.home.asked_at.remove(&user).is_some()
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Code(text) => {
            app.home.code = clean_code(&text);
            app.home.code_error = None;
            app.home.join_failure = None;
            Vec::new()
        }
        Msg::Join => {
            if server_down(app) || app.host.is_open() || app.guest.is_some() {
                return Vec::new();
            }
            let code = app.home.code.clone();
            if !is_valid_room_code(&code) {
                app.home.code_error = Some(if code.len() < ROOM_CODE_LEN {
                    t!("home-code-length", length = ROOM_CODE_LEN)
                } else {
                    t!("home-code-invalid").to_owned()
                });
                return Vec::new();
            }
            app.home.code.clear();
            joining::start(app, code)
        }
        Msg::AcceptIdentity => joining::accept_identity(app),
        Msg::CancelIdentity => {
            app.home.join_failure = None;
            Vec::new()
        }
        Msg::Accept(code) => {
            if server_down(app) || app.host.is_open() || app.guest.is_some() {
                return Vec::new();
            }
            app.invitations.retain(|invitation| invitation.code != code);
            prune_times(app);
            joining::start(app, code)
        }
        Msg::Ignore(user) => {
            let now = app.now;
            let (gone, kept): (Vec<Invitation>, Vec<Invitation>) =
                std::mem::take(&mut app.invitations)
                    .into_iter()
                    .partition(|invitation| invitation.from_user == user);
            app.invitations = kept;
            for invitation in gone {
                start_leaving(app, invitation, now);
            }
            prune_times(app);
            Vec::new()
        }
        Msg::Share => {
            if server_down(app) && !app.host.is_open() {
                return Vec::new();
            }
            app.update(Message::Navigate(Page::Host))
        }
        Msg::Invite(user) => {
            if !app.host.is_open() {
                return update(app, Msg::Share);
            }
            if room_code(app).is_none() {
                return Vec::new();
            }
            let name = friend_name(app, user);
            app.toast(Tone::Info, t!("home-invitation-sent", name = name));
            vec![Effect::Invite(user)]
        }
        Msg::AskToJoin(user) => {
            if server_down(app) || !can_ask(app) || app.home.asked_at.contains_key(&user) {
                return Vec::new();
            }
            let hosting = app.friends.loaded().is_some_and(|friends| {
                friends
                    .friends
                    .iter()
                    .any(|f| f.id == user && f.online && f.activity == Activity::Hosting)
            });
            if !hosting {
                return Vec::new();
            }
            let name = friend_name(app, user);
            app.home.asked_at.insert(user, app.now);
            app.toast(Tone::Info, t!("home-ask-sent", name = name));
            vec![Effect::AskToJoin(user)]
        }
        Msg::AddFriend => {
            let mut effects = app.update(Message::Navigate(Page::Friends));
            if !app.friends_page.adding {
                effects.extend(app.update(Message::Friends(FriendsMsg::ToggleAdd)));
            }
            effects
        }
    }
}

pub(crate) fn room_code(app: &App) -> Option<&str> {
    app.host.room.as_ref().and_then(|room| room.code.as_deref())
}

pub fn on_event(app: &mut App, event: &Event) {
    match event {
        Event::Invited(invitation) => {
            app.home.invited_at.insert(invitation.from_user, app.now);
        }
        Event::Friends(Ok(_)) | Event::Presence { .. } | Event::Activity { .. } => {
            app.home.friends_updated = Some(app.now);
            if let Event::Friends(Ok(list)) = event {
                let now = if app.friends.loaded().is_some() {
                    app.now
                } else {
                    app.now
                        .checked_sub(Duration::from_secs(60))
                        .unwrap_or(app.now)
                };
                let seen = &mut app.home.requests_seen;
                seen.retain(|id, _| list.incoming.iter().any(|request| request.id == *id));
                for request in &list.incoming {
                    seen.entry(request.id).or_insert(now);
                }
            }
            match event {
                Event::Presence {
                    user,
                    online: false,
                } => {
                    app.home.asked_at.remove(user);
                }
                Event::Activity { user, activity } if *activity != Activity::Hosting => {
                    app.home.asked_at.remove(user);
                }
                _ => {}
            }
        }
        Event::JoinDeclined { from_user, .. } => {
            app.home.asked_at.remove(from_user);
        }
        Event::JoinRequestFailed { .. } => app.home.asked_at.clear(),
        Event::FriendChanged(result) => friends::on_changed(app, result),
        _ => {}
    }
}
