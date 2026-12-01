use super::*;

impl App {
    pub(super) fn call_room(self: &Arc<Self>, method: &str, text: &str) -> Result<Value, Failure> {
        match method {
            "set_route" => {
                let route: Route = args(text)?;
                coroom_transport::nat::set_default_route(route.gateway.map(|gateway| {
                    coroom_transport::nat::DefaultRoute {
                        gateway,
                        mtu: route.mtu,
                    }
                }));
                Ok(Value::Null)
            }
            "set_roots" => {
                let roots: Roots = args(text)?;
                Ok(Value::from(coroom_transport::tls::set_platform_roots_pem(
                    &roots.pem,
                )))
            }
            "set_decoders" => {
                let list: Decoders = args(text)?;
                let count = list.decoders.len();
                *lock(&self.devices.decoders) = list.decoders;
                Ok(Value::from(count))
            }
            "set_touch_config" => {
                let gestures: Gestures = args(text)?;
                let config = TouchConfig::new(
                    gestures.touch_slop,
                    gestures.tap_timeout_ms,
                    gestures.long_press_timeout_ms,
                    gestures.double_tap_timeout_ms,
                );
                *lock(&self.devices.touch_config) = config;
                if let Some(guest) = self.guest() {
                    guest.set_touch_config(config);
                }
                Ok(Value::Null)
            }
            "set_touch_mode" => {
                let mode: Mode = args(text)?;
                let mode = match mode.mode.as_str() {
                    "trackpad" => TouchMode::Trackpad,
                    "direct" => TouchMode::Direct,
                    other => return Err(Failure::unknown(format!("unknown touch mode: {other}"))),
                };
                *lock(&self.devices.touch_mode) = mode;
                if let Some(guest) = self.guest() {
                    guest.set_touch_mode(mode);
                }
                Ok(Value::Null)
            }
            "set_game_volume" => {
                let volume: Volume = args(text)?;
                let percent = volume.percent.min(200);
                lock(&self.settings).game_volume = percent;
                if let Some(guest) = self.guest() {
                    guest.audio().set_game_gain(percent as f32 / 100.0);
                }
                Ok(Value::Null)
            }
            "set_join_muted" => {
                let muted: Muted = args(text)?;
                lock(&self.settings).join_muted = muted.muted;
                Ok(Value::Null)
            }
            "set_mic_muted" => {
                let muted: Muted = args(text)?;
                let guest = self.guest().ok_or_else(|| Failure::unknown(NOT_IN_ROOM))?;
                guest.audio().set_mic_muted(muted.muted);
                Ok(Value::Null)
            }
            "set_video_paused" => {
                let paused: Paused = args(text)?;
                self.guest()
                    .ok_or_else(|| Failure::unknown(NOT_IN_ROOM))?
                    .set_video_paused(paused.paused)?;
                Ok(Value::Null)
            }
            "pads" => Ok(guest::pad_list(&self.devices)),
            "guest_readiness" => {
                let facts: crate::readiness::GuestFacts = args(text)?;
                let decoders = lock(&self.devices.decoders).clone();
                Ok(crate::readiness::rows(&crate::readiness::guest_checks(
                    &decoders, &facts,
                )))
            }
            "join" => {
                let join: Join = args(text)?;
                self.join(join)?;
                Ok(Value::Null)
            }
            "leave" => {
                self.leave();
                Ok(Value::Null)
            }
            "send_chat" => {
                let message: Text = args(text)?;
                self.guest()
                    .ok_or_else(|| Failure::unknown(NOT_IN_ROOM))?
                    .send_chat(&message.text)?;
                Ok(Value::Null)
            }
            "stats" => Ok(self.guest().map_or(Value::Null, |guest| guest.stats())),
            "log_files" => Ok(Value::from(
                crate::log::files(self.store.dir())
                    .into_iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect::<Vec<_>>(),
            )),
            _ => Err(Failure::unknown(format!("unknown operation: {method}"))),
        }
    }
}
