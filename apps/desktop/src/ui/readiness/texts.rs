use coroom_session::readiness::{Check, Failure};

pub fn label(check: Check) -> &'static str {
    match check {
        Check::RemoteControl => t!("readiness-remote-control"),
        Check::ScreenCapture => t!("readiness-capture"),
        Check::VideoEncoder => t!("readiness-encoder"),
        Check::VirtualControllers => t!("readiness-virtual-pads"),
        Check::HostAudio | Check::GuestAudio => t!("readiness-audio"),
        Check::ControllerChosen => t!("readiness-controller"),
        Check::ControllersReadable => t!("readiness-pads-read"),
        Check::VideoDecoder => t!("readiness-decoder"),
    }
}

pub fn failure_text(failure: &Failure) -> &'static str {
    match failure {
        Failure::RemoteControlNotAllowed => t!("readiness-failed-remote-control"),
        Failure::RemoteControlRefused => t!("readiness-failed-refused"),
        Failure::RemoteControlUnavailable => t!("readiness-failed-unavailable"),
        Failure::NoScreenCapture => t!("readiness-failed-capture"),
        Failure::NoVideoEncoder => t!("readiness-failed-encoder"),
        Failure::NoVirtualControllers => t!("readiness-failed-virtual-pads"),
        Failure::AudioUnavailable => t!("readiness-failed-audio"),
        Failure::AudioDeviceMissing { output: true, .. } => t!("readiness-failed-output"),
        Failure::AudioDeviceMissing { output: false, .. } => t!("readiness-failed-microphone"),
        Failure::NoController => t!("readiness-failed-controller"),
        Failure::ChosenControllerMissing { .. } => t!("readiness-failed-chosen"),
        Failure::ControllersUnreadable => t!("readiness-failed-pads-read"),
        Failure::NoVideoDecoder => t!("readiness-failed-decoder"),
    }
}
