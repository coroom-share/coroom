use super::*;
use crate::ui::readiness;

const PADS_SETTLE: Duration = Duration::from_millis(300);

fn connected_pads(
    chosen: &coroom_session::input::gamepad::PadChoice,
) -> Vec<coroom_session::input::gamepad::ConnectedPad> {
    use coroom_session::input::gamepad::{GamepadCapture, NoLink};
    match GamepadCapture::spawn(Arc::new(NoLink), chosen.clone()) {
        Ok(capture) => {
            thread::sleep(PADS_SETTLE);
            capture.pads()
        }
        Err(err) => {
            tracing::info!(error = %err, "controllers cannot be read for the checks");
            Vec::new()
        }
    }
}

impl Backend {
    pub(crate) fn execute_system(&mut self, effect: Effect, app: &App) {
        match effect {
            Effect::SaveSettings => self.save_settings(app, false),
            Effect::ForgetCredentials(url) => self.spawn("forget", move |notify| {
                if let Err(err) = forget_credentials(&url) {
                    notify(Message::Event(failed(err)));
                }
            }),
            Effect::SaveRestoreTokens(tokens) => {
                let path = crate::portal::restore_tokens_path();
                self.spawn("portal", move |notify| {
                    if let Err(err) = tokens.save(&path) {
                        notify(Message::Event(failed(err)));
                    }
                });
            }
            Effect::CheckReadiness {
                checks,
                microphone,
                output,
                chosen,
                saved,
                pads,
            } => self.spawn("readiness", move |notify| {
                let input = coroom_session::readiness::ReadinessInput {
                    controllers: if pads {
                        connected_pads(&chosen)
                    } else {
                        Vec::new()
                    },
                    microphone,
                    output,
                    chosen,
                    remote_control_saved: saved,
                };
                let readiness = coroom_session::readiness::run(&checks, &input);
                notify(Message::Readiness(readiness::Msg::Results(readiness)));
            }),
            Effect::ReadIdentity { url, tcp_port } => self.spawn("identity", move |notify| {
                let read = account::probe_server(&url, tcp_port)
                    .map(|probe| probe.fingerprint)
                    .map_err(|err| err.to_string());
                notify(Message::Event(Event::IdentityRead(read)));
            }),
            Effect::AllowRemoteControl => self.spawn("remote-control", |notify| {
                let answer = coroom_session::readiness::allow_remote_control();
                notify(Message::Readiness(readiness::Msg::Allowed(answer)));
            }),
            Effect::RunDoctor => self.spawn("diagnostics", |notify| {
                let lines = crate::doctor::report().unwrap_or_else(|err| vec![err]);
                notify(Message::Event(Event::Doctor(lines)));
            }),
            Effect::MicTest(request) => {
                if let (Some(running), Some(request)) = (&self.mic_test, &request)
                    && running.same_devices(request)
                {
                    running.set_gain(request.gain);
                    return;
                }
                if let Some(running) = self.mic_test.take() {
                    running.stop.store(true, Ordering::Release);
                }
                if let Some(request) = request {
                    let running = Arc::new(RunningMicTest::new(&request));
                    self.mic_test = Some(Arc::clone(&running));
                    self.spawn("prueba-micro", move |notify| {
                        run_mic_test(&request, &running, &notify);
                    });
                }
            }
            Effect::LoadAudioDevices => self.spawn("audio", |notify| {
                use coroom_session::audio::DeviceKind;
                let result = coroom_session::audio::list_devices().map(|devices| {
                    devices
                        .into_iter()
                        .filter(|device| device.kind != DeviceKind::Application)
                        .map(|device| AudioDevice {
                            input: device.kind == DeviceKind::Source,
                            name: device.name,
                            description: device.description,
                            default: device.default,
                        })
                        .collect()
                });
                notify(Message::Event(Event::AudioDevices(result)));
            }),
            Effect::CheckUpdates => {
                let version = app.version;
                self.spawn("version", move |notify| {
                    let result = crate::update::check(version).map_err(|err| {
                        tracing::warn!(error = %err, "could not check for updates");
                        crate::update::update_text(&err)
                    });
                    notify(Message::Event(Event::UpdateChecked {
                        result,
                        at: crate::update::unix_now(),
                    }));
                });
            }
            Effect::UpdateCommand(command) => {
                let notify = Arc::clone(&self.notify);
                self.updates
                    .execute(command, app.update.updater.channel(), move |report| {
                        notify(Message::Event(Event::UpdateReport(report)));
                    });
            }
            Effect::ProbeProtocol { url, tcp_port } => self.spawn("protocol", move |notify| {
                let result = account::probe_server(&url, tcp_port)
                    .map(|probe| probe.protocol)
                    .map_err(|err| account::account_text(&err));
                notify(Message::Event(Event::ProtocolChecked {
                    host: crate::ui::app::host_of(&url),
                    result,
                }));
            }),
            Effect::OpenFolder(folder) => self.spawn("folder", move |notify| {
                if let Err(err) = crate::update::open_folder(&folder) {
                    notify(Message::Event(failed(err)));
                }
            }),
            Effect::OpenUrl(url) => self.spawn("link", move |notify| {
                if let Err(err) = crate::update::open_url(&url) {
                    tracing::warn!(error = %err, "could not open a link");
                    notify(Message::Event(Event::Failed(t!(
                        "backend-could-not-open-url-err",
                        url = url,
                        path = log_path()
                    ))));
                }
            }),
            Effect::LoadShareOptions(source) => self.spawn("share", move |notify| {
                notify(Message::Event(Event::ShareOptions(share_options(source))));
            }),
            Effect::PickShare(source) => self.spawn("pick", move |notify| {
                let picked = match coroom_session::capture::pick_share(source.kind()) {
                    Ok(picked) => Ok(picked),
                    Err(coroom_session::capture::CaptureError::PermissionDenied) => Ok(None),
                    Err(err) => {
                        tracing::warn!(error = %err, "the system picker failed");
                        Err(crate::remote::RoomError::Capture(err).user_text())
                    }
                };
                notify(Message::Event(Event::SharePicked(source, picked)));
            }),
            Effect::LoadVideoSupport => {
                let hdr_display = self.hdr_display;
                self.spawn("video", move |notify| {
                    notify(Message::Event(Event::VideoSupport(video_support(
                        hdr_display,
                    ))));
                });
            }
            Effect::Copy(_)
            | Effect::SetFullscreen(_)
            | Effect::Quit
            | Effect::SetImmersive(_)
            | Effect::SetPadChoice(_)
            | Effect::RescanControllers => {}
            _ => {}
        }
    }
}
