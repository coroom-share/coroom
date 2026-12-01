#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Host,
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Check {
    RemoteControl,
    ScreenCapture,
    VideoEncoder,
    VirtualControllers,
    HostAudio,
    ControllerChosen,
    ControllersReadable,
    VideoDecoder,
    GuestAudio,
}

impl Check {
    pub const HOST: [Check; 5] = [
        Check::RemoteControl,
        Check::ScreenCapture,
        Check::VideoEncoder,
        Check::VirtualControllers,
        Check::HostAudio,
    ];

    pub const GUEST: [Check; 4] = [
        Check::ControllerChosen,
        Check::ControllersReadable,
        Check::VideoDecoder,
        Check::GuestAudio,
    ];

    pub fn side(self) -> Side {
        if Check::HOST.contains(&self) {
            Side::Host
        } else {
            Side::Guest
        }
    }

    pub fn of(side: Side) -> &'static [Check] {
        match side {
            Side::Host => &Check::HOST,
            Side::Guest => &Check::GUEST,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    RemoteControlNotAllowed,
    RemoteControlRefused,
    RemoteControlUnavailable,
    NoScreenCapture,
    NoVideoEncoder,
    NoVirtualControllers,
    AudioUnavailable,
    AudioDeviceMissing { output: bool, name: String },
    NoController,
    ChosenControllerMissing { name: String },
    ControllersUnreadable,
    NoVideoDecoder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    Allow,
    ChooseDevice,
    ChooseController,
}

impl Failure {
    pub fn fix(&self) -> Option<Fix> {
        match self {
            Failure::RemoteControlNotAllowed => Some(Fix::Allow),
            Failure::AudioDeviceMissing { .. } => Some(Fix::ChooseDevice),
            Failure::NoController | Failure::ChosenControllerMissing { .. } => {
                Some(Fix::ChooseController)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckState {
    Ready,
    Checking,
    Failed(Failure),
}

impl CheckState {
    pub fn is_failed(&self) -> bool {
        matches!(self, CheckState::Failed(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Readiness {
    pub states: Vec<(Check, CheckState)>,
}

impl Readiness {
    pub fn checking(checks: &[Check]) -> Self {
        Self {
            states: checks
                .iter()
                .map(|check| (*check, CheckState::Checking))
                .collect(),
        }
    }

    pub fn state(&self, check: Check) -> Option<&CheckState> {
        self.states
            .iter()
            .find(|(c, _)| *c == check)
            .map(|(_, state)| state)
    }

    pub fn set(&mut self, check: Check, state: CheckState) {
        match self.states.iter_mut().find(|(c, _)| *c == check) {
            Some((_, current)) => *current = state,
            None => self.states.push((check, state)),
        }
    }

    pub fn first_failed(&self, side: Side) -> Option<Check> {
        Check::of(side)
            .iter()
            .copied()
            .find(|check| self.state(*check).is_some_and(CheckState::is_failed))
    }

    pub fn all_ready(&self, side: Side) -> bool {
        Check::of(side)
            .iter()
            .all(|check| self.state(*check) == Some(&CheckState::Ready))
    }
}
