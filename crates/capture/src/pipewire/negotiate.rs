use pipewire as pw;
use pw::spa;
use spa::pod::deserialize::PodDeserializer;
use spa::pod::{ChoiceValue, Object, Pod, Value};
use spa::utils::{Choice, ChoiceEnum};

use super::backend;
use super::diag::describe_format;
use super::params::{buffer_params, fixated_params, has_modifier, serialize, shm_format};
use super::pixels::{channel_order, is_half_float};
use super::state::StreamState;
use super::stream::pods;
use crate::CaptureError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Negotiation {
    Fixate { modifier: u64 },
    Ready { dmabuf: bool },
    Shm,
}

pub(super) fn negotiate(format: &Object, offered: &[u64]) -> Negotiation {
    let modifier = format
        .properties
        .iter()
        .find(|property| property.key == spa::sys::SPA_FORMAT_VIDEO_modifier)
        .map(|property| &property.value);
    let pick = |default: i64, alternatives: &[i64]| {
        std::iter::once(&default)
            .chain(alternatives)
            .map(|&m| m as u64)
            .find(|m| offered.contains(m))
            .map_or(Negotiation::Shm, |modifier| Negotiation::Fixate {
                modifier,
            })
    };
    let fixed = |modifier: i64| {
        if offered.contains(&(modifier as u64)) {
            Negotiation::Ready { dmabuf: true }
        } else {
            Negotiation::Shm
        }
    };
    match modifier {
        None => Negotiation::Ready { dmabuf: false },
        Some(Value::Long(modifier)) => fixed(*modifier),
        Some(Value::Choice(ChoiceValue::Long(Choice(_, choice)))) => match choice {
            ChoiceEnum::None(modifier) => fixed(*modifier),
            ChoiceEnum::Enum {
                default,
                alternatives,
            } => pick(*default, alternatives),
            ChoiceEnum::Range { default, .. }
            | ChoiceEnum::Step { default, .. }
            | ChoiceEnum::Flags { default, .. } => pick(*default, &[]),
        },
        Some(_) => Negotiation::Shm,
    }
}

fn update(stream: &pw::stream::Stream, params: &[Vec<u8>]) -> Result<(), CaptureError> {
    stream.update_params(&mut pods(params)?).map_err(backend)
}

fn next_step(state: &StreamState, param: &Pod) -> Negotiation {
    match PodDeserializer::deserialize_from::<Value>(param.as_bytes()) {
        Ok((_, Value::Object(object))) => {
            let offered: &[u64] = if state.mailbox.shm_only() {
                &[]
            } else {
                &state.offered
            };
            negotiate(&object, offered)
        }
        _ if has_modifier(param) => Negotiation::Shm,
        _ => Negotiation::Ready { dmabuf: false },
    }
}

pub(super) fn format_changed(
    stream: &pw::stream::Stream,
    state: &mut StreamState,
    id: u32,
    param: Option<&Pod>,
) {
    let Some(param) = param else {
        return;
    };
    if id != spa::param::ParamType::Format.as_raw() {
        return;
    }
    if state.format.parse(param).is_err() {
        state
            .mailbox
            .fail(backend("PipeWire negotiated an unreadable format"));
        return;
    }
    let format = state.format.format();
    if channel_order(format).is_none() && !is_half_float(format) {
        state.mailbox.fail(CaptureError::Unsupported(format!(
            "unsupported PipeWire format: {format:?}"
        )));
        return;
    }
    let result = match next_step(state, param) {
        Negotiation::Shm => {
            tracing::info!(
                ?format,
                "PipeWire: no modifier in common with the compositor; asking for shared memory"
            );
            state
                .diag
                .set_format(format!("{format:?}, asking for shared memory"));
            serialize(Value::Object(shm_format(state.options.max_fps)))
                .and_then(|shm| update(stream, &[shm]))
        }
        Negotiation::Fixate { modifier } => {
            tracing::info!(
                ?format,
                modifier = format_args!("{modifier:#x}"),
                "PipeWire: the compositor proposes modifiers; fixating one"
            );
            state
                .diag
                .set_format(format!("{format:?}, fixating modifier {modifier:#x}"));
            fixated_params(format, modifier, state.options)
                .and_then(|params| update(stream, &params))
        }
        Negotiation::Ready { dmabuf } => {
            state.dmabuf = dmabuf;
            let described = describe_format(&state.format, dmabuf);
            tracing::info!(format = %described, "PipeWire: format negotiated");
            state.diag.set_format(described);
            buffer_params(dmabuf)
                .and_then(|(buffers, meta, header)| update(stream, &[buffers, meta, header]))
        }
    };
    if let Err(err) = result {
        state.mailbox.fail(err);
    }
}
