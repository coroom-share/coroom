use super::*;

impl App {
    pub(super) fn call_account(
        self: &Arc<Self>,
        method: &str,
        text: &str,
    ) -> Result<Value, Failure> {
        let store = &self.store as &dyn AccountStorage;
        match method {
            "resume" => {
                let server: Server = args(text)?;
                if server.server.is_none() && store.last_server().is_none() {
                    return Err(Failure::unknown(NOT_SIGNED_IN));
                }
                let (_, signed) = account::resume(store, &server.options())?;
                Ok(signed_in(&signed))
            }
            "sign_in" => {
                let request: SignIn = args(text)?;
                let options = ServerOptions {
                    server: Some(request.server),
                    trust_fingerprint: request.trust_fingerprint,
                    tcp_port: request.tcp_port,
                };
                let invitation = request
                    .invitation
                    .as_deref()
                    .filter(|code| !code.trim().is_empty())
                    .map(|code| (code, request.display_name.as_deref()));
                let signed = account::sign_in(
                    store,
                    &options,
                    &request.username,
                    &request.password,
                    &self.device,
                    invitation,
                )?;
                Ok(signed_in(&signed))
            }
            "logout" => {
                self.stop_lobby();
                let server: Server = args(text)?;
                account::logout(store, &server.options())
                    .map(Value::from)
                    .map_err(|err| Failure::new(Sentence::logged("error_saved_account"), err))
            }
            "probe_server" => {
                let probe: Probe = args(text)?;
                let found = account::probe_server(&probe.url, probe.tcp_port)?;
                let gap = coroom_session::update::protocol_gap(found.protocol).map(|gap| {
                    let (kind, server, client) = crate::update::gap_kind(gap);
                    json!({ "kind": kind, "server": server, "client": client })
                });
                Ok(json!({
                    "name": found.name,
                    "version": found.version,
                    "protocol": found.protocol,
                    "protocol_gap": gap,
                    "http3": found.http3,
                    "udp_reachable": found.udp_reachable,
                    "fingerprint": found.fingerprint,
                    "untrusted": found.untrusted,
                }))
            }
            "friends" => {
                let session = self.session(text)?;
                let friends = account::list_friends(&session)?;
                serde_json::to_value(friends).map_err(|err| Failure::unknown(err.to_string()))
            }
            "request_friend" => {
                let session = self.session("")?;
                let who: Username = args(text)?;
                change(account::request_friend(&session, &who.username)?)
            }
            "accept_request" => {
                let id: Id = args(text)?;
                change(account::accept_request(&self.session("")?, id.id)?)
            }
            "decline_request" => {
                let id: Id = args(text)?;
                change(account::decline_request(&self.session("")?, id.id)?)
            }
            "remove_friend" => {
                let id: Id = args(text)?;
                change(account::remove_friend(&self.session("")?, id.id)?)
            }
            "avatar" => {
                let request: Avatar = args(text)?;
                let path = self.avatar(&request).inspect_err(|error| {
                    tracing::warn!(
                        user = request.user,
                        version = request.version,
                        %error,
                        "could not fetch the avatar"
                    );
                })?;
                Ok(path.map_or(Value::Null, |path| {
                    Value::from(path.to_string_lossy().into_owned())
                }))
            }
            "lobby_start" => {
                let server: Server = args(text)?;
                self.start_lobby(server.options());
                Ok(Value::Null)
            }
            "lobby_stop" => {
                self.stop_lobby();
                Ok(Value::Null)
            }
            "ask_to_join" => {
                let user: User = args(text)?;
                self.send_lobby(SignalMessage::JoinRequest { to_user: user.user })?;
                Ok(Value::Null)
            }
            _ => Err(Failure::unknown(format!("unknown operation: {method}"))),
        }
    }
}

fn change(change: account::FriendChange) -> Result<Value, Failure> {
    serde_json::to_value(sentence::friend_change(&change))
        .map_err(|err| Failure::unknown(err.to_string()))
}
