use coroom_proto::control::{ControlMessage, Member, PadState, SealedChat};
use proptest::prelude::*;

pub fn message() -> impl Strategy<Value = ControlMessage> {
    prop_oneof![
        any::<bool>().prop_map(|allowed| ControlMessage::VoicePermission { allowed }),
        any::<bool>().prop_map(|active| ControlMessage::Sharing { active }),
        Just(ControlMessage::HandoffOffer),
        Just(ControlMessage::HandoffCancel),
        prop::option::of("[A-Z2-9]{6}").prop_map(|code| ControlMessage::HandoffReply { code }),
        ("[A-Z2-9]{6}", ".{0,40}")
            .prop_map(|(code, host_name)| ControlMessage::MoveToRoom { code, host_name }),
        (any::<u32>(), any::<bool>())
            .prop_map(|(guest, speaking)| ControlMessage::VoiceState { guest, speaking }),
        (1u8..=8, any::<bool>()).prop_map(|(slot, raw)| ControlMessage::GamepadMode { slot, raw }),
        (1u8..=8, prop::collection::vec(any::<u8>(), 1..64))
            .prop_map(|(slot, data)| ControlMessage::GamepadOutput { slot, data }),
        (1u8..=8, any::<u16>(), any::<u16>())
            .prop_map(|(slot, strong, weak)| ControlMessage::GamepadRumble { slot, strong, weak }),
        any::<bool>().prop_map(|paused| ControlMessage::VideoPaused { paused }),
        (1u8..=8, 0u8..3, ".{0,40}", prop::option::of(".{0,40}")).prop_map(
            |(slot, kind, reason, note)| ControlMessage::GamepadStatus {
                slot,
                state: match kind {
                    0 => PadState::Ready,
                    1 => PadState::Paused,
                    _ => PadState::Failed(reason),
                },
                note,
            }
        ),
        prop::collection::vec(
            (
                any::<u32>(),
                any::<u32>(),
                "[a-zñ ]{0,32}",
                any::<u64>(),
                prop::option::of(any::<u64>())
            ),
            0..8
        )
        .prop_map(|members| ControlMessage::Members {
            members: members
                .into_iter()
                .map(|(guest, leaf, name, user, avatar)| Member {
                    guest,
                    leaf,
                    name,
                    user,
                    avatar
                })
                .collect(),
        }),
        (0u8..3, sealed_chat()).prop_map(|(kind, sealed)| match kind {
            0 => ControlMessage::Chat(sealed),
            1 => ControlMessage::ChatHistory(sealed),
            _ => ControlMessage::ChatClear(sealed),
        }),
    ]
}

fn sealed_chat() -> impl Strategy<Value = SealedChat> {
    (
        any::<u64>(),
        any::<u32>(),
        any::<u64>(),
        prop::collection::vec(any::<u8>(), 0..96),
    )
        .prop_map(|(epoch, sender_leaf, counter, ciphertext)| SealedChat {
            epoch,
            sender_leaf,
            counter,
            ciphertext,
        })
}
