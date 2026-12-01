use super::*;

impl App {
    pub(super) fn call_update(
        self: &Arc<Self>,
        method: &str,
        text: &str,
    ) -> Result<Value, Failure> {
        match method {
            "update_configure" => {
                let config: crate::update::Config = args(text)?;
                self.updates.configure(config, &self.emitter());
                self.update_state()
            }
            "update_check" => {
                let check: UpdateCheck = args(text)?;
                if check.extra && !check.manual {
                    self.updates.check_extra(&self.emitter());
                } else {
                    self.updates.check(check.manual, &self.emitter());
                }
                self.update_state()
            }
            "update_set_metered" => {
                let on: On = args(text)?;
                self.updates.set_metered(on.on, &self.emitter());
                self.update_state()
            }
            "update_set_check" => {
                let on: On = args(text)?;
                self.updates.set_enabled(on.on, &self.emitter());
                self.update_state()
            }
            "update_set_auto" => {
                let on: On = args(text)?;
                self.updates.set_auto(on.on, &self.emitter());
                self.update_state()
            }
            "update_retry" => {
                self.updates.retry(&self.emitter());
                self.update_state()
            }
            "update_now" => {
                self.updates.update_now(&self.emitter());
                self.update_state()
            }
            "update_install" => self
                .updates
                .install()
                .map(Value::from)
                .map_err(|err| Failure::new(sentence::Sentence::new("update_close_room"), err)),
            "update_state" => self.update_state(),
            _ => Err(Failure::unknown(format!("unknown operation: {method}"))),
        }
    }
}
