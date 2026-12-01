use coroom_proto::signal::{Activity, ErrorCode, OwnRoom, SignalMessage};
use proptest::prelude::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

fn addr() -> impl Strategy<Value = SocketAddr> {
    prop_oneof![
        (any::<u32>(), any::<u16>())
            .prop_map(|(ip, port)| SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), port)),
        (any::<u128>(), any::<u16>())
            .prop_map(|(ip, port)| SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip)), port)),
    ]
}

fn bytes() -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(any::<u8>(), 0..256)
}

pub fn message() -> impl Strategy<Value = SignalMessage> {
    prop_oneof![12 => room(), 14 => social()]
}

fn room() -> impl Strategy<Value = SignalMessage> {
    prop_oneof![
        (any::<u16>(), ".{0,40}", any::<[u8; 32]>()).prop_map(
            |(protocol_version, token, device_pk)| SignalMessage::Auth {
                protocol_version,
                token,
                device_pk,
            }
        ),
        (any::<[u8; 32]>(), ".{0,40}")
            .prop_map(|(identity_pk, name)| SignalMessage::CreateRoom { identity_pk, name }),
        "[A-Z2-9]{6}".prop_map(|code| SignalMessage::RoomCreated { code }),
        ("[A-Z2-9]{6}", any::<[u8; 32]>(), bytes()).prop_map(|(code, identity_pk, key_package)| {
            SignalMessage::JoinRoom {
                code,
                identity_pk,
                key_package,
            }
        }),
        (
            any::<u64>(),
            any::<[u8; 32]>(),
            any::<u32>(),
            any::<u64>(),
            ".{0,40}",
            prop::option::of(any::<u64>())
        )
            .prop_map(
                |(room_id, host_pk, your_peer_id, host_user, host_name, host_avatar)| {
                    SignalMessage::Joined {
                        room_id,
                        host_pk,
                        your_peer_id,
                        host_user,
                        host_name,
                        host_avatar,
                    }
                }
            ),
        (
            any::<u32>(),
            any::<[u8; 32]>(),
            bytes(),
            any::<u64>(),
            ".{0,40}",
            prop::option::of(any::<u64>()),
            prop::option::of(".{0,40}")
        )
            .prop_map(
                |(peer_id, identity_pk, key_package, user, name, avatar, device)| {
                    SignalMessage::PeerJoined {
                        peer_id,
                        identity_pk,
                        key_package,
                        user,
                        name,
                        avatar,
                        device,
                    }
                }
            ),
        any::<u32>().prop_map(|peer_id| SignalMessage::PeerLeft { peer_id }),
        (
            any::<u32>(),
            any::<u32>(),
            prop::collection::vec(addr(), 0..8)
        )
            .prop_map(|(from_peer, to_peer, addrs)| SignalMessage::Candidates {
                from_peer,
                to_peer,
                addrs
            }),
        addr().prop_map(|addr| SignalMessage::Observed { addr }),
        (any::<u32>(), prop::option::of(any::<u32>()), bytes()).prop_map(
            |(from_peer, to_peer, payload)| SignalMessage::Mls {
                from_peer,
                to_peer,
                payload
            }
        ),
        (bytes(), any::<u32>())
            .prop_map(|(token, max_kbps)| SignalMessage::RelayToken { token, max_kbps }),
        any::<u32>().prop_map(|peer_id| SignalMessage::Kick { peer_id }),
    ]
}

fn social() -> impl Strategy<Value = SignalMessage> {
    prop_oneof![
        prop::collection::vec(("[A-Z2-9]{6}", ".{0,40}"), 0..4).prop_map(|rooms| {
            SignalMessage::OwnRooms {
                rooms: rooms
                    .into_iter()
                    .map(|(code, device)| OwnRoom { code, device })
                    .collect(),
            }
        }),
        (any::<u64>(), "[A-Z2-9]{6}")
            .prop_map(|(to_user, code)| SignalMessage::Invite { to_user, code }),
        (any::<u64>(), ".{0,40}", "[A-Z2-9]{6}").prop_map(|(from_user, from_name, code)| {
            SignalMessage::Invited {
                from_user,
                from_name,
                code,
            }
        }),
        (any::<u64>(), any::<bool>())
            .prop_map(|(user, online)| SignalMessage::Presence { user, online }),
        (any::<u64>(), prop::option::of(any::<u64>()))
            .prop_map(|(user, avatar)| SignalMessage::Avatar { user, avatar }),
        (any::<u64>(), prop::sample::select(Activity::ALL.to_vec()))
            .prop_map(|(user, activity)| SignalMessage::Activity { user, activity }),
        any::<u64>().prop_map(|to_user| SignalMessage::JoinRequest { to_user }),
        (any::<u64>(), ".{0,40}").prop_map(|(from_user, from_name)| SignalMessage::JoinRequested {
            from_user,
            from_name
        }),
        any::<u64>().prop_map(|to_user| SignalMessage::JoinDecline { to_user }),
        (any::<u64>(), ".{0,40}").prop_map(|(from_user, from_name)| SignalMessage::JoinDeclined {
            from_user,
            from_name
        }),
        (any::<u64>(), ".{0,40}").prop_map(|(from_user, from_name)| {
            SignalMessage::FriendRequested {
                from_user,
                from_name,
            }
        }),
        ".{0,40}".prop_map(|message| SignalMessage::QuotaExceeded { message }),
        Just(SignalMessage::RelayDisabled),
        ".{0,40}".prop_map(|message| SignalMessage::Error {
            code: ErrorCode::RoomFull,
            message
        }),
    ]
}
