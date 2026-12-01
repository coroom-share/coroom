use super::*;

pub fn retry_trigger(app: &App, event: &Event) -> bool {
    match event {
        Event::SignedIn(Ok(_))
        | Event::Friends(Ok(_))
        | Event::AvatarChanged(Ok(_))
        | Event::Guest(coroom_session::remote::SessionEvent::Members(_)) => true,
        Event::ServerStatus { online: true, .. } => app.server_status.online != Some(true),
        _ => false,
    }
}

pub fn on_event(app: &mut App, event: &Event) -> Option<Vec<Effect>> {
    Some(match event {
        Event::AvatarPicked(Ok(Some(path))) => {
            app.avatars.busy = true;
            app.avatars.error = None;
            vec![Effect::UploadAvatar(path.clone())]
        }
        Event::AvatarPicked(Ok(None)) => Vec::new(),
        Event::AvatarPicked(Err(err)) => {
            app.avatars.error = Some(err.clone());
            Vec::new()
        }
        Event::AvatarChanged(result) => {
            app.avatars.busy = false;
            match result {
                Ok(version) => {
                    if let Some(account) = app.account.as_mut() {
                        account.avatar = *version;
                    }
                    app.toast(
                        Tone::Success,
                        if version.is_some() {
                            t!("avatar-updated")
                        } else {
                            t!("avatar-removed")
                        },
                    );
                }
                Err(err) => app.avatars.error = Some(err.clone()),
            }
            Vec::new()
        }
        Event::AvatarLoaded { version, image } => {
            app.avatars.loaded(*version, image.clone());
            Vec::new()
        }
        Event::Avatar { user, avatar } => {
            changed(app, *user, *avatar);
            Vec::new()
        }
        _ => return None,
    })
}

pub(crate) fn changed(app: &mut App, user: u64, avatar: Option<u64>) {
    if let Some(account) = app.account.as_mut()
        && account.user_id == user
    {
        account.avatar = avatar;
    }
    if let Load::Loaded(friends) = &mut app.friends {
        let requests = friends
            .incoming
            .iter_mut()
            .chain(friends.outgoing.iter_mut());
        for friend in friends
            .friends
            .iter_mut()
            .chain(requests.map(|request| &mut request.user))
        {
            if friend.id == user {
                friend.avatar = avatar;
            }
        }
    }
    if let Some(room) = app.host.room.as_mut() {
        for status in room.guests.iter_mut().filter(|status| status.user == user) {
            status.avatar = avatar;
        }
    }
    if let Some(state) = app.guest.as_mut() {
        for member in state
            .members
            .iter_mut()
            .filter(|member| member.user == user)
        {
            member.avatar = avatar;
        }
    }
}

pub fn wanted(app: &App) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    if let Some(account) = &app.account
        && let Some(version) = account.avatar
    {
        out.push((account.user_id, version));
    }
    if let Some(friends) = app.friends.loaded() {
        let requests = friends.incoming.iter().chain(&friends.outgoing);
        for friend in friends
            .friends
            .iter()
            .chain(requests.map(|request| &request.user))
        {
            if let Some(version) = friend.avatar {
                out.push((friend.id, version));
            }
        }
    }
    if let Some(room) = &app.host.room {
        out.extend(
            room.guests
                .iter()
                .filter_map(|guest| Some((guest.user, guest.avatar?))),
        );
    }
    if let Some(guest) = &app.guest {
        out.extend(
            guest
                .members
                .iter()
                .filter_map(|member| Some((member.user, member.avatar?))),
        );
    }
    out
}

pub fn requests(app: &mut App) -> Option<Effect> {
    let wanted = wanted(app);
    let missing = app.avatars.missing(wanted);
    (!missing.is_empty()).then_some(Effect::FetchAvatars(missing))
}
