use super::*;

pub(super) fn session_event(app: &mut App, event: SessionEvent) -> Vec<Effect> {
    let now = app.now;
    let Some(state) = app.guest.as_mut() else {
        return Vec::new();
    };
    match event {
        SessionEvent::Joined {
            host_name,
            host_fingerprint,
            safety_number,
        } => {
            state.host_name = Some(host_name.clone());
            state.host_fingerprint = Some(host_fingerprint.clone());
            state.safety_number = Some(safety_number.to_string());
            app.settings.remember_peer(KnownPeer {
                name: host_name,
                fingerprint: host_fingerprint,
                safety_number: safety_number.to_string(),
            });
            return vec![Effect::SaveSettings];
        }
        SessionEvent::EpochChanged { .. } => state.keys = true,
        SessionEvent::Connected { path, remote } => {
            state.path = Some(path);
            state.remote = Some(remote);
        }
        SessionEvent::Candidates { relay_reason, .. } => state.relay_reason = relay_reason,
        SessionEvent::QualityEstimate { rtt_ms, level } => {
            state.estimate = Some(Estimate {
                rtt_ms,
                level,
                at: now,
            });
        }
        SessionEvent::VideoCodec { codec, detail } => {
            state.codec = Some(format!(
                "{codec} ({})",
                detail.trim_start_matches("decoded by ")
            ));
        }
        SessionEvent::Reconnecting {
            attempt,
            of,
            retry_in,
            reason,
        } => {
            state.reconnecting = Some(Reconnecting {
                attempt,
                of,
                at: now + retry_in,
                reason,
            });
        }
        SessionEvent::Reconnected { path } => {
            state.reconnecting = None;
            state.path = Some(path);
            if path == Path::Direct {
                state.relay_reason = None;
            }
            app.toast(Tone::Success, t!("room-connection-recovered"));
        }
        SessionEvent::RelayUnavailable(message) => {
            app.toast(
                Tone::Warning,
                t!(
                    "room-without-relay-message",
                    message = crate::remote::relay_text(&message)
                ),
            );
        }
        SessionEvent::Warning(warning) => {
            app.toast(Tone::Warning, crate::remote::warning_text(&warning));
        }
        SessionEvent::Audio(issue) => app.toast(Tone::Warning, settings::audio_issue_text(&issue)),
        SessionEvent::HandoffOffered => {
            let host = state
                .host_name
                .clone()
                .unwrap_or_else(|| t!("room-the-host").to_owned());
            app.dialog = Some(Dialog::HandoffOffered { host });
        }
        SessionEvent::HandoffCancelled => {
            let mut effects = Vec::new();
            let mut changed = matches!(app.dialog, Some(Dialog::HandoffOffered { .. }));
            if changed {
                app.dialog = None;
            }
            let host = &mut app.host;
            match std::mem::take(&mut host.takeover) {
                Takeover::None => {}
                Takeover::Opening if host.room.is_none() => {
                    host.takeover = Takeover::Withdrawn;
                    changed = true;
                }
                Takeover::Withdrawn => host.takeover = Takeover::Withdrawn,
                Takeover::Opening | Takeover::Replied(_) => {
                    changed = true;
                    host.takeover = Takeover::Withdrawn;
                    if !host.stopping {
                        host.stopping = true;
                        effects.push(Effect::StopHost);
                    }
                }
            }
            if changed {
                app.toast(Tone::Info, t!("room-host-withdrew-room"));
            }
            return effects;
        }
        SessionEvent::MoveToRoom { code, host_name } => {
            if app.host.takeover == Takeover::Replied(code.clone()) {
                app.host.takeover = Takeover::None;
                return leave(app);
            }
            if state.moving_to.is_none() && !state.leaving {
                app.carried_mute = state.stats.as_ref().map(|stats| stats.mic_muted);
                state.moving_to = Some(code);
                app.toast(
                    Tone::Info,
                    t!("room-room-hands-over-a", name = host_name.as_str()),
                );
                return leave(app);
            }
        }
        SessionEvent::VideoStalled(stalled) => state.set_stalled(stalled, now),
        SessionEvent::Sharing(active) => {
            let changed = state.host_sharing.is_some_and(|before| before != active);
            state.host_sharing = Some(active);
            let now = app.now;
            state.tick(now);
            if changed {
                app.toast(
                    Tone::Info,
                    if active {
                        t!("room-host-shares")
                    } else {
                        t!("room-host-left-share")
                    },
                );
            }
        }
        SessionEvent::Members(members) => {
            let mut effects = Vec::new();
            let present = |leaf: u32| members.iter().any(|member| member.leaf == leaf);
            for leaf in state.muted.iter().copied().filter(|leaf| !present(*leaf)) {
                effects.push(Effect::SetVoiceMuted {
                    host: false,
                    source: leaf,
                    muted: false,
                });
            }
            for leaf in state.volumes.keys().copied().filter(|leaf| !present(*leaf)) {
                effects.push(Effect::SetVoiceGain {
                    host: false,
                    source: leaf,
                    gain: voice_gain(DEFAULT_VOICE_VOLUME),
                });
            }
            state.muted.retain(|leaf| present(*leaf));
            state.volumes.retain(|leaf, _| present(*leaf));
            for member in members.iter().filter(|member| !member.you) {
                let muted = app.settings.audio.voice_muted(&member.name);
                if muted != state.muted.contains(&member.leaf) {
                    if muted {
                        state.muted.insert(member.leaf);
                    } else {
                        state.muted.remove(&member.leaf);
                    }
                    effects.push(Effect::SetVoiceMuted {
                        host: false,
                        source: member.leaf,
                        muted,
                    });
                }
            }
            for member in members.iter().filter(|member| !member.you) {
                if state.volumes.contains_key(&member.leaf) {
                    continue;
                }
                let percent = app.settings.audio.voice_volume(&member.name);
                if percent != DEFAULT_VOICE_VOLUME {
                    state.volumes.insert(member.leaf, percent);
                    effects.push(Effect::SetVoiceGain {
                        host: false,
                        source: member.leaf,
                        gain: voice_gain(percent),
                    });
                }
            }
            state.members = members;
            return effects;
        }
        _ => {}
    }
    Vec::new()
}
