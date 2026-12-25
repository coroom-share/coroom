use super::*;

impl Backend {
    pub(crate) fn execute_room(&mut self, effect: Effect, app: &App) {
        let account = app
            .account
            .as_ref()
            .map(|account| account_options(&account.server));
        match effect {
            Effect::StartHost(request) => {
                if let Some(options) = account {
                    self.start_host(options, request, &app.settings);
                }
            }
            Effect::StopHost => {
                let host = lock(&self.host).take();
                if let Some(session) = host {
                    tracing::info!("closing the room");
                    close_detached(session);
                }
            }
            Effect::SwitchSource(request) => self.switch_source(request, &app.settings),
            Effect::SetAppAudio(audio) => {
                if let coroom_session::audio::GameCapture::Apps(filter) = audio
                    && let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).set_app_audio(filter)
                {
                    (self.notify)(Message::Event(session_failed(&err)));
                }
            }
            Effect::PreviewVisible(visible) => self.set_preview_visible(visible),
            Effect::SetEncoding => self.set_video(VideoRequest::Encoding {
                codec: codec_preference(app.settings.video.codec),
                encoder: app.settings.video.encoder.backend(),
                max_size: app.settings.video.max_resolution.size(),
                fps: app.settings.video.fps,
            }),
            Effect::SendChat(text) => self.send_chat(text),
            Effect::ClearChat => self.clear_chat(),
            Effect::Picture(job) => self.picture(job),
            Effect::ChatNotify { title, body } => self.spawn("notice", move |_| {
                desktop_notification("chat", &title, &body);
            }),
            Effect::RoomNotify(body) => self.spawn("notice", move |_| {
                desktop_notification("room", "Coroom", &body);
            }),
            Effect::Sound(event) => {
                if let Some(request) = crate::ui::sound::playback(&app.settings, event) {
                    self.spawn("sound", move |_| crate::ui::sound::play(&request));
                }
            }
            Effect::PickSound(event) => self.spawn("tone", move |notify| {
                let picked = crate::ui::sound::pick_checked();
                notify(Message::Settings(
                    crate::ui::screens::settings::Msg::SoundPicked(event, picked),
                ));
            }),
            Effect::FocusChat(_)
            | Effect::CursorToEnd(_)
            | Effect::ChatToEnd
            | Effect::FocusWindow
            | Effect::PasteText { .. } => {}
            Effect::SetVoiceMuted {
                host,
                source,
                muted,
            } => {
                if let Some(audio) = self.room_audio(host) {
                    audio.set_voice_muted(source, muted);
                }
            }
            Effect::SetVoiceGain { host, source, gain } => {
                if let Some(audio) = self.room_audio(host) {
                    audio.set_voice_gain(source, gain);
                }
            }
            Effect::SetSoftwareDecoder(on) => {
                if let Some(run) = lock(&self.guest).as_ref() {
                    lock(&run.session).set_software_decoder(on);
                }
            }
            Effect::OfferHandoff(guest) => {
                if let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).offer_handoff(guest)
                {
                    tracing::warn!(error = %err, "could not offer the room");
                    (self.notify)(Message::Event(Event::HandedOver(Err(
                        crate::remote::session_text(&err),
                    ))));
                }
            }
            Effect::ReplyHandoff(code) => {
                if let Some(run) = lock(&self.guest).as_ref()
                    && let Err(err) = lock(&run.session).reply_handoff(code)
                {
                    tracing::warn!(error = %err, "could not answer the room");
                }
            }
            Effect::CancelHandoff(guest) => {
                if let Some(session) = lock(&self.host).clone()
                    && let Err(err) = lock(&session).cancel_handoff(guest)
                {
                    tracing::warn!(error = %err, "could not withdraw the room offer");
                }
            }
            Effect::HandOver { code, host_name } => {
                let Some(session) = lock(&self.host).clone() else {
                    return;
                };
                self.spawn("pasar-sala", move |notify| {
                    let moving = lock(&session).move_to_room(&code, &host_name);
                    let result = moving
                        .map(|waiter| {
                            if !waiter.wait(HANDOVER_WAIT) {
                                tracing::warn!(
                                    segundos = HANDOVER_WAIT.as_secs(),
                                    "someone is still in the room after the notice; closing anyway"
                                );
                            }
                            code
                        })
                        .map_err(|err| {
                            tracing::warn!(error = %err, "could not hand over the room");
                            crate::remote::session_text(&err)
                        });
                    notify(Message::Event(Event::HandedOver(result)));
                });
            }
            Effect::SetMicMuted { host, muted } => {
                if let Some(audio) = self.room_audio(host) {
                    audio.set_mic_muted(muted);
                }
            }
            Effect::SetMicGain { host, gain } => {
                if let Some(audio) = self.room_audio(host) {
                    audio.set_mic_gain(gain);
                }
            }
            Effect::SetNoiseQuality { host, quality } => {
                if let Some(audio) = self.room_audio(host) {
                    self.spawn("noise", move |_| {
                        if let Err(err) = audio.set_noise_quality(quality) {
                            tracing::warn!(error = %err, ?quality, "noise suppression not changed");
                        }
                    });
                }
            }
            Effect::SwitchAudioDevice {
                host,
                input,
                device,
                previous,
            } => {
                let Some(audio) = self.room_audio(host) else {
                    return;
                };
                self.spawn("device", move |notify| {
                    use coroom_session::remote::audio::DeviceSwitchError;
                    let result = if input {
                        coroom_session::audio::mic_source(device.as_deref())
                            .map_err(DeviceSwitchError::Open)
                            .and_then(|mic| audio.replace_mic(mic))
                    } else {
                        match audio.speaker_format() {
                            Some(format) => {
                                coroom_session::audio::playback_sink(device.as_deref(), format)
                                    .map_err(DeviceSwitchError::Open)
                                    .and_then(|sink| audio.replace_speaker(sink))
                            }
                            None => Err(DeviceSwitchError::NotRunning),
                        }
                    };
                    if let Err(err) = &result {
                        tracing::warn!(error = %err, input, "could not switch device");
                    }
                    notify(Message::Event(Event::AudioDeviceSwitched {
                        input,
                        device,
                        previous,
                        result,
                    }));
                });
            }
            Effect::SetGameGain { gain } => {
                if let Some(controls) = self.guest_controls() {
                    controls.audio.set_game_gain(gain);
                }
            }
            effect => self.execute_guest(effect, app),
        }
    }
}
