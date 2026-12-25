use coroom_proto::control::{
    ChatEntry, ChatImage, ChatImageFormat, ControlMessage, Feedback, Hello, Role,
};
use coroom_proto::media::Track;
use proptest::prelude::*;

mod media;
mod room;

pub fn message() -> impl Strategy<Value = ControlMessage> {
    prop_oneof![10 => link(), 8 => media::message(), 14 => room::message()]
}

pub fn chat_entry() -> impl Strategy<Value = ChatEntry> {
    (
        any::<[u32; 2]>(),
        "[a-zA-Zñ ]{0,24}",
        "\\PC{0,64}",
        any::<u64>(),
        prop::option::of(chat_image()),
    )
        .prop_map(|([guest, leaf], name, text, at_unix_ms, image)| ChatEntry {
            guest,
            leaf,
            name,
            text,
            at_unix_ms,
            image,
        })
}

pub fn chat_image() -> impl Strategy<Value = ChatImage> {
    (
        any::<[u8; 16]>(),
        any::<[u8; 32]>(),
        prop::sample::select(ChatImageFormat::ALL.to_vec()),
        any::<[u16; 2]>(),
        any::<u32>(),
        (1u8..=16, 1u8..=16),
    )
        .prop_map(|(id, key, format, [width, height], sealed_len, preview)| {
            let (preview_width, preview_height) = preview;
            ChatImage {
                id,
                key,
                format,
                width,
                height,
                sealed_len,
                preview_width,
                preview_height,
                preview: vec![0x5a; usize::from(preview_width) * usize::from(preview_height) * 3],
            }
        })
}

fn track() -> impl Strategy<Value = Track> {
    prop::sample::select(Track::ALL.to_vec())
}

fn link() -> impl Strategy<Value = ControlMessage> {
    prop_oneof![
        (any::<u16>(), any::<[u8; 32]>(), any::<bool>()).prop_map(
            |(protocol_version, identity_pk, host)| ControlMessage::Hello(Hello {
                protocol_version,
                identity_pk,
                role: if host { Role::Host } else { Role::Guest },
            })
        ),
        (
            any::<u32>(),
            any::<u64>(),
            any::<u32>(),
            prop::collection::vec((any::<u32>(), any::<i32>()), 0..16),
            any::<u32>()
        )
            .prop_map(
                |(highest_group, received_bytes, lost_objects, owd_samples, ecn_ce)| {
                    ControlMessage::Feedback(Feedback {
                        highest_group,
                        received_bytes,
                        lost_objects,
                        owd_samples,
                        ecn_ce,
                    })
                }
            ),
        (
            track(),
            any::<u32>(),
            prop::collection::vec(any::<u16>(), 0..32)
        )
            .prop_map(|(track, group, missing)| ControlMessage::Nack {
                track,
                group,
                missing
            }),
        any::<u32>().prop_map(|group| ControlMessage::KeyframeRequest { group }),
        any::<u64>().prop_map(|t| ControlMessage::Ping { t }),
        (any::<u64>(), any::<u64>()).prop_map(|(t, t_recv)| ControlMessage::Pong { t, t_recv }),
        any::<u32>().prop_map(|kbps| ControlMessage::TargetBitrate { kbps }),
        (any::<u32>(), any::<[u16; 2]>(), any::<[u32; 2]>()).prop_map(
            |(train, [sent, received], [bytes, span_us])| ControlMessage::ProbeResult {
                train,
                sent,
                received,
                bytes,
                span_us
            }
        ),
        Just(ControlMessage::Bye),
        (track(), any::<u32>(), any::<[u64; 4]>()).prop_map(|(track, group, t)| {
            ControlMessage::FrameTiming {
                track,
                group,
                captured_us: t[0],
                encoded_us: t[1],
                encrypted_us: t[2],
                sent_us: t[3],
            }
        }),
    ]
}
