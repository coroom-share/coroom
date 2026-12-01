use super::*;

impl App {
    pub(crate) fn dispatch_event(&mut self, event: Event) -> Vec<Effect> {
        match event {
            event @ (Event::AvatarPicked(_)
            | Event::AvatarChanged(_)
            | Event::AvatarLoaded { .. }
            | Event::Avatar { .. }) => avatars::on_event(self, &event).unwrap_or_default(),
            Event::Probed { .. } | Event::SignedIn(_) | Event::NoSavedSession => {
                login::on_event(self, event)
            }
            Event::SignedOut(result) => {
                self.account = None;
                self.friends = Load::Idle;
                self.invitations.clear();
                self.own_rooms.clear();
                self.screen = Screen::Login;
                self.login.step = login::Step::Servers;
                self.login.password.clear();
                match result {
                    Ok(text) => self.toast(Tone::Success, text),
                    Err(err) => self.toast(Tone::Warning, err),
                }
                Vec::new()
            }
            Event::Friends(result) => {
                self.friends = match result {
                    Ok(friends) => Load::Loaded(friends),
                    Err(err) => Load::Failed(err),
                };
                host::on_friends(self);
                Vec::new()
            }
            Event::FriendChanged(result) => {
                self.friends_page.busy = false;
                match result {
                    Ok(text) => {
                        self.friends_page.add_name.clear();
                        self.friends_page.add_error = None;
                        self.toast(Tone::Success, text);
                        vec![Effect::LoadFriends]
                    }
                    Err(err) => {
                        self.friends_page.add_error = Some(err);
                        Vec::new()
                    }
                }
            }
            Event::Presence { user, online } => {
                if let Load::Loaded(friends) = &mut self.friends
                    && let Some(friend) = friends.friends.iter_mut().find(|f| f.id == user)
                {
                    friend.online = online;
                    if !online {
                        friend.activity = Activity::Idle;
                    }
                }
                host::on_friends(self);
                Vec::new()
            }
            Event::Activity { user, activity } => {
                if let Load::Loaded(friends) = &mut self.friends
                    && let Some(friend) = friends.friends.iter_mut().find(|f| f.id == user)
                {
                    friend.activity = activity;
                }
                host::on_friends(self);
                Vec::new()
            }
            Event::OwnRooms(rooms) => {
                self.own_rooms = rooms;
                Vec::new()
            }
            Event::JoinRequested {
                from_user,
                from_name,
            } => {
                host::on_join_requested(self, from_user, from_name);
                Vec::new()
            }
            Event::FriendRequested {
                from_user,
                from_name,
            } => {
                let known = self.friends.loaded().is_some_and(|friends| {
                    friends
                        .incoming
                        .iter()
                        .any(|request| request.user.id == from_user)
                });
                if !known {
                    self.toast(
                        Tone::Info,
                        t!("app-name-wants-be-your-friend", name = from_name),
                    );
                }
                if !matches!(self.friends, Load::Loaded(_)) {
                    self.friends = Load::Loading;
                }
                vec![Effect::LoadFriends]
            }
            event => self.dispatch_later(event),
        }
    }
}
