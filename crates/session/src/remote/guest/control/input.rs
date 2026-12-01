use coroom_input::Rumble;
use coroom_input::capture::Allowed;
use coroom_transport::proto::control::ControlMessage;

use super::super::super::Core;
use crate::latency::InputLatency;

pub(super) fn on_message(core: &Core, message: ControlMessage) {
    let input = &core.guest_input;
    match message {
        ControlMessage::InputPermissions {
            keyboard_mouse,
            gamepad_slot,
        } => input.set_allowed(Allowed {
            keyboard_mouse,
            gamepad_slot,
        }),
        ControlMessage::HostFrameSize { width, height } => input.set_frame(width, height),
        ControlMessage::InputReport {
            samples,
            p50_us,
            p95_us,
            applied,
            dropped,
            queue_p50_us,
            network_p50_us,
            inject_p50_us,
            repaired,
        } => {
            let report = InputLatency {
                samples: samples as usize,
                p50_us: u64::from(p50_us),
                p95_us: u64::from(p95_us),
                p99_us: u64::from(p95_us),
                max_us: u64::from(p95_us),
                applied,
                dropped,
                queue_p50_us: u64::from(queue_p50_us),
                network_p50_us: u64::from(network_p50_us),
                inject_p50_us: u64::from(inject_p50_us),
                repaired,
            };
            input.set_report(report);
            core.ledger.set_input_report(report);
        }
        ControlMessage::GamepadMode { slot, raw } => input.set_pad_mode(slot, raw),
        ControlMessage::GamepadStatus { slot, state, note } => {
            if let crate::remote::HostPadState::Failed(reason) = &state {
                tracing::warn!(slot, %reason, "the host could not create the controller");
            }
            input.set_pad_report(slot, state, note);
        }
        ControlMessage::GamepadOutput { slot, data } => input.push_pad_output(slot, data),
        ControlMessage::GamepadRumble { slot, strong, weak } => {
            input.set_pad_rumble(slot, Rumble::new(strong, weak));
        }
        _ => {}
    }
}
