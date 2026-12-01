use coroom_session::codec::mediacodec::info::{self, AndroidDecoderInfo};
use coroom_session::readiness::{Check, CheckState, Failure};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::sentence::Sentence;

#[derive(Debug, Default, Deserialize)]
pub struct GuestFacts {
    #[serde(default)]
    pub unreadable_controllers: u32,
}

pub fn guest_checks(
    decoders: &[AndroidDecoderInfo],
    facts: &GuestFacts,
) -> Vec<(Check, CheckState)> {
    let video = if info::choose(decoders.to_vec()).is_empty() {
        CheckState::Failed(Failure::NoVideoDecoder)
    } else {
        CheckState::Ready
    };
    let controllers = if facts.unreadable_controllers > 0 {
        CheckState::Failed(Failure::ControllersUnreadable)
    } else {
        CheckState::Ready
    };
    vec![
        (Check::VideoDecoder, video),
        (Check::ControllersReadable, controllers),
    ]
}

pub fn failure_sentence(failure: &Failure) -> Sentence {
    Sentence::new(match failure {
        Failure::NoVideoDecoder => "error_no_decoder",
        Failure::ControllersUnreadable => "readiness_controller_unreadable",
        _ => "error_unknown",
    })
}

pub fn rows(checks: &[(Check, CheckState)]) -> Value {
    Value::from(
        checks
            .iter()
            .map(|(check, state)| {
                let failure = match state {
                    CheckState::Failed(failure) => Some(failure_sentence(failure)),
                    CheckState::Ready | CheckState::Checking => None,
                };
                json!({ "check": name(*check), "failure": failure })
            })
            .collect::<Vec<_>>(),
    )
}

fn name(check: Check) -> &'static str {
    match check {
        Check::VideoDecoder => "video_decoder",
        Check::ControllersReadable => "controllers_readable",
        _ => "other",
    }
}

#[cfg(test)]
mod tests;
