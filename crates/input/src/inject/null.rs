use super::*;

#[derive(Debug, Clone)]
pub struct NullSink {
    reason: String,
}

impl NullSink {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl InputSink for NullSink {
    fn inject(&mut self, _event: &InputEvent, _guest: GuestId) -> Result<(), InputError> {
        Err(InputError::Unsupported(self.reason.clone()))
    }

    fn release_all(&mut self, _guest: GuestId) -> Result<(), InputError> {
        Ok(())
    }

    fn assign_gamepad(&mut self, _slot: u8) -> Result<(), InputError> {
        Err(InputError::GamepadUnavailable(self.reason.clone()))
    }

    fn release_gamepad(&mut self, _slot: u8) -> Result<(), InputError> {
        Ok(())
    }

    fn describe(&self) -> String {
        format!("no injection ({})", self.reason)
    }
}
