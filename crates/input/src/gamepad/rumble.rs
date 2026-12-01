use super::*;

pub trait Motors {
    fn set(&mut self, rumble: Rumble) -> Result<(), String>;
}

#[derive(Debug)]
pub struct PadRumble {
    name: String,
    help: &'static str,
    current: Rumble,
    applied: u64,
    failed: u64,
    warned: bool,
}

impl PadRumble {
    pub fn new(name: &str, help: &'static str) -> Self {
        Self {
            name: name.to_owned(),
            help,
            current: Rumble::OFF,
            applied: 0,
            failed: 0,
            warned: false,
        }
    }

    pub fn deliver(&mut self, motors: &mut dyn Motors, rumble: Rumble) {
        if rumble == self.current {
            return;
        }
        match motors.set(rumble) {
            Ok(()) => {
                if self.applied == 0 {
                    debug!(name = %self.name, ?rumble, "first host rumble on the gamepad");
                }
                self.applied += 1;
                self.current = rumble;
            }
            Err(err) => {
                self.failed += 1;
                self.current = Rumble::OFF;
                if !std::mem::replace(&mut self.warned, true) {
                    warn!(
                        "gamepad \"{}\" does not vibrate with what the host asks ({err}); {}",
                        self.name, self.help
                    );
                } else {
                    debug!(error = %err, "gamepad rumble");
                }
            }
        }
    }

    pub fn stop(&mut self, motors: &mut dyn Motors) {
        self.deliver(motors, Rumble::OFF);
    }

    pub fn forget(&mut self) {
        self.current = Rumble::OFF;
    }

    pub fn current(&self) -> Rumble {
        self.current
    }

    pub fn counts(&self) -> (u64, u64) {
        (self.applied, self.failed)
    }

    pub fn warned(&self) -> bool {
        self.warned
    }
}
