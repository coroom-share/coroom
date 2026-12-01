use super::*;

impl Backend {
    pub fn execute(&mut self, effect: Effect, app: &App) {
        let account = app
            .account
            .as_ref()
            .map(|account| account_options(&account.server));
        match effect {
            Effect::Probe { url, tcp_port } => self.spawn("probe-server", move |notify| {
                let result = account::probe_server(&url, tcp_port)
                    .map_err(|err| account::account_text(&err));
                notify(Message::Event(Event::Probed { url, result }));
            }),
            Effect::SignIn {
                server,
                username,
                password,
                device,
                invitation,
            } => self.spawn("session", move |notify| {
                let options = account_options(&server);
                let invitation = invitation
                    .as_ref()
                    .map(|(code, name)| (code.as_str(), name.as_deref()));
                let result = account::sign_in(&options, &username, &password, &device, invitation)
                    .map(|signed| account_info(server, signed))
                    .map_err(|err| account::account_text(&err));
                notify(Message::Event(Event::SignedIn(result)));
            }),
            Effect::Restore => {
                let servers = app.settings.servers.clone();
                self.spawn("restore", move |notify| {
                    notify(Message::Event(restore(&servers)));
                });
            }
            Effect::Resume(server) => {
                self.spawn("restore", move |notify| {
                    notify(Message::Event(resume_server(server)));
                });
            }
            Effect::SignOut => {
                if let Some(options) = account {
                    self.spawn("close", move |notify| {
                        let result = account::logout(&options);
                        notify(Message::Event(Event::SignedOut(result)));
                    });
                }
            }
            Effect::LoadFriends => self.with_session(account, "friends", |session| {
                Event::Friends(
                    account::list_friends(&session).map_err(|err| account::account_text(&err)),
                )
            }),
            Effect::AddFriend(name) => self.with_session(account, "friends", move |session| {
                Event::FriendChanged(friend_result(account::request_friend(&session, &name)))
            }),
            Effect::AcceptFriend(request) => self.with_session(account, "friends", move |s| {
                Event::FriendChanged(friend_result(account::accept_request(&s, request)))
            }),
            Effect::DeclineFriend(request) => self.with_session(account, "friends", move |s| {
                Event::FriendChanged(friend_result(account::decline_request(&s, request)))
            }),
            Effect::RemoveFriend(user) => self.with_session(account, "friends", move |s| {
                Event::FriendChanged(friend_result(account::remove_friend(&s, user)))
            }),
            Effect::LoadDevices => self.with_session(account, "devices", |s| {
                Event::Devices(account::devices(&s).map_err(|err| account::account_text(&err)))
            }),
            Effect::RevokeDevice(device) => self.with_session(account, "devices", move |s| {
                Event::DeviceRevoked(
                    account::revoke_device(&s, device)
                        .map(|()| t!("account-device-signed-out").to_owned())
                        .map_err(|err| account::account_text(&err)),
                )
            }),
            Effect::LoadUsage => {
                self.with_session(account, "usage", |s| Event::Usage(account::usage(&s)));
            }
            Effect::FetchAvatars(wanted) => self.spawn("avatars", move |notify| {
                let session = account.as_ref().and_then(|o| account::session(o).ok());
                crate::ui::avatars::fetch(
                    session,
                    &crate::ui::avatars::disk_cache(),
                    wanted,
                    &notify,
                );
            }),
            Effect::PickAvatar => self.spawn("avatar", move |notify| {
                let picked = crate::ui::avatars::pick_image();
                notify(Message::Event(Event::AvatarPicked(picked)));
            }),
            Effect::UploadAvatar(path) => self.spawn("avatar", move |notify| {
                match account.as_ref().map(account::session) {
                    Some(Ok(session)) => {
                        let cache = crate::ui::avatars::disk_cache();
                        crate::ui::avatars::upload(&session, &cache, &path, &notify);
                    }
                    Some(Err(err)) => notify(Message::Event(Event::AvatarChanged(Err(err)))),
                    None => {}
                }
            }),
            Effect::RemoveAvatar => self.with_session(account, "avatar", |session| {
                Event::AvatarChanged(account::remove_avatar(&session).map(|()| None))
            }),
            Effect::StartLobby => {
                if let Some(options) = account {
                    self.start_lobby(options);
                }
            }
            Effect::StopLobby => self.stop_lobby(),
            effect => self.execute_room(effect, app),
        }
    }
}

fn friend_result(
    result: Result<account::FriendChange, account::FriendError>,
) -> Result<String, String> {
    result
        .map(|change| account::friend_change_text(&change))
        .map_err(|err| account::friend_text(&err))
}
