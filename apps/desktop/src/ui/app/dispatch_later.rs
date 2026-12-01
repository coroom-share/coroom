use super::*;

impl App {
    pub(crate) fn dispatch_later(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::JoinDeclined { from_name, .. } => {
                self.toast(
                    Tone::Info,
                    t!("app-name-not-can-let-you-in-join", name = from_name),
                );
                Vec::new()
            }
            Event::JoinRequestFailed { message } => {
                self.toast(Tone::Warning, message);
                Vec::new()
            }
            Event::ServerStatus { rtt_ms, online } => {
                self.server_status = ServerStatus {
                    rtt_ms: if online {
                        rtt_ms
                    } else {
                        self.server_status.rtt_ms
                    },
                    online: Some(online),
                };
                if online {
                    self.update.protocol = None;
                    self.update.protocol_asked = None;
                }
                Vec::new()
            }
            Event::Invited(invitation) => {
                if home::take_asked(self, invitation.from_user) && !home::server_down(self) {
                    self.toast(
                        Tone::Success,
                        t!("app-name-you-lets-join", name = invitation.from_name),
                    );
                    return home::update(self, home::Msg::Accept(invitation.code));
                }
                self.invitations
                    .retain(|known| known.from_user != invitation.from_user);
                self.toast(
                    Tone::Info,
                    t!(
                        "app-you-invites-a-their-room",
                        from_name = invitation.from_name,
                        code = invitation.code
                    ),
                );
                self.invitations.insert(0, invitation);
                Vec::new()
            }
            Event::Usage(result) => {
                self.usage = result.ok();
                Vec::new()
            }
            Event::Doctor(_) => {
                diagnostics::on_event(self, &event);
                settings_screen::on_event(self, event)
            }
            Event::Devices(_)
            | Event::DeviceRevoked(_)
            | Event::AudioDevices(_)
            | Event::MicLevel(_)
            | Event::AudioDeviceSwitched { .. } => settings_screen::on_event(self, event),
            Event::HostStarted(_)
            | Event::Host(_)
            | Event::HostGuests(..)
            | Event::PreviewUnavailable
            | Event::HostEnded(_)
            | Event::HandedOver(_)
            | Event::SourceSwitched(_)
            | Event::VideoChanged(_) => {
                let mut effects = chat::on_event(self, &event);
                diagnostics::on_event(self, &event);
                effects.extend(host::on_event(self, event));
                effects
            }
            Event::GuestStarted(_)
            | Event::Guest(_)
            | Event::GuestStats(_)
            | Event::GuestEnded(_) => {
                let mut effects = chat::on_event(self, &event);
                diagnostics::on_event(self, &event);
                effects.extend(guest::on_event(self, event));
                effects
            }
            Event::JoinFailed(failure) => home::joining::on_failed(self, failure),
            Event::IdentityRead(read) => home::joining::on_identity(self, read),
            Event::UpdateChecked { result, at } => self.update_checked(result, at),
            Event::UpdateReport(report) => self.update_report(report),
            Event::ProtocolRejected => self.protocol_rejected(),
            Event::ProtocolChecked { host, result } => self.protocol_checked(host, result),
            Event::ShareOptions(options) => {
                host::on_share_options(self, options);
                Vec::new()
            }
            Event::SharePicked(source, picked) => host::on_share_picked(self, source, picked),
            Event::ShareRestoreToken(kind, token) => host::on_restore_token(self, kind, token),
            Event::VideoSupport(support) => {
                self.video_support = Some(support);
                Vec::new()
            }
            Event::ChatFailed(_) => chat::on_event(self, &event),
            Event::Failed(err) => {
                self.toast(Tone::Error, err);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}
