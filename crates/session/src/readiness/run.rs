use coroom_audio::{DeviceInfo, DeviceKind};
use coroom_codec::Capabilities;
use coroom_input::gamepad::{ConnectedPad, PadChoice};

use super::{Check, CheckState, Failure, Readiness};

#[derive(Debug, Clone, Default)]
pub struct ReadinessInput {
    pub microphone: Option<String>,
    pub output: Option<String>,
    pub controllers: Vec<ConnectedPad>,
    pub chosen: PadChoice,
    pub remote_control_saved: bool,
}

pub fn run(checks: &[Check], input: &ReadinessInput) -> Readiness {
    let mut readiness = Readiness::default();
    for check in checks {
        readiness.set(*check, run_one(*check, input));
    }
    readiness
}

pub fn run_one(check: Check, input: &ReadinessInput) -> CheckState {
    let failure = match check {
        Check::RemoteControl => probe(
            coroom_input::inject::remote_control_ready(),
            Failure::RemoteControlUnavailable,
        )
        .or_else(|| remote_control_failure(cfg!(target_os = "linux"), input.remote_control_saved)),
        Check::ScreenCapture => match coroom_capture::probe_screen_capture() {
            Ok(Some(_)) => None,
            Ok(None) => probe(Err("not compiled in".to_owned()), Failure::NoScreenCapture),
            Err(err) => probe(Err(err.to_string()), Failure::NoScreenCapture),
        },
        Check::VirtualControllers => probe(
            coroom_input::inject::virtual_pads_ready(),
            Failure::NoVirtualControllers,
        ),
        Check::ControllersReadable => probe(
            coroom_input::gamepad::controllers_readable(),
            Failure::ControllersUnreadable,
        ),
        Check::VideoEncoder => Capabilities::probe()
            .encoders
            .is_empty()
            .then_some(Failure::NoVideoEncoder),
        Check::VideoDecoder => Capabilities::probe()
            .decoders
            .is_empty()
            .then_some(Failure::NoVideoDecoder),
        Check::HostAudio | Check::GuestAudio => match coroom_audio::list_devices() {
            Ok(devices) => audio_failure(&devices, input),
            Err(err) => {
                tracing::info!(error = %err, "audio devices cannot be listed");
                Some(Failure::AudioUnavailable)
            }
        },
        Check::ControllerChosen => controller_failure(&input.controllers, &input.chosen),
    };
    failure.map_or(CheckState::Ready, CheckState::Failed)
}

pub(super) fn remote_control_failure(asks_each_time: bool, saved: bool) -> Option<Failure> {
    (asks_each_time && !saved).then_some(Failure::RemoteControlNotAllowed)
}

fn probe(result: Result<(), String>, failure: Failure) -> Option<Failure> {
    result
        .inspect_err(|err| tracing::info!(error = %err, ?failure, "readiness check failed"))
        .err()
        .map(|_| failure)
}

pub(super) fn audio_failure(devices: &[DeviceInfo], input: &ReadinessInput) -> Option<Failure> {
    let missing = |chosen: Option<&String>, kind: DeviceKind| {
        chosen
            .filter(|name| {
                !devices
                    .iter()
                    .any(|device| device.kind == kind && &device.name == *name)
            })
            .cloned()
    };
    if let Some(name) = missing(input.output.as_ref(), DeviceKind::Sink) {
        return Some(Failure::AudioDeviceMissing { output: true, name });
    }
    missing(input.microphone.as_ref(), DeviceKind::Source).map(|name| Failure::AudioDeviceMissing {
        output: false,
        name,
    })
}

pub(super) fn controller_failure(pads: &[ConnectedPad], chosen: &PadChoice) -> Option<Failure> {
    match chosen {
        PadChoice::Pad(key) if !pads.iter().any(|pad| &pad.key == key) => {
            Some(Failure::ChosenControllerMissing {
                name: key.name.clone(),
            })
        }
        PadChoice::Pad(_) => None,
        PadChoice::Auto if pads.is_empty() => Some(Failure::NoController),
        PadChoice::Auto => None,
    }
}
