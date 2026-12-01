use super::*;

pub(crate) fn guest_status(id: u32, name: &str, permissions: Permissions, rtt: f64) -> GuestStatus {
    let relayed = id != 1;
    GuestStatus {
        guest: GuestId(id),
        user: u64::from(id) + 1,
        avatar: crate::ui::shots::sample_avatar(name),
        name: name.to_owned(),
        public_key: [id as u8; 32],
        fingerprint: format!("{:02x}", id + 0xb0).repeat(32),
        safety_number: safety(),
        permissions,
        leaf: id,
        path: Some(if relayed { Path::Relayed } else { Path::Direct }),
        remote: Some(if relayed {
            "198.51.100.7:4433".parse().expect("dirección")
        } else {
            "192.0.2.24:50412".parse().expect("dirección")
        }),
        rtt_ms: Some(rtt),
        target_kbps: Some(if relayed { 9_500 } else { 18_400 }),
        link_kbps: Some(if relayed { 21_000 } else { 48_000 }),
        candidates: if relayed {
            vec![CandidateReport {
                addr: "198.51.100.40:50000".parse().expect("dirección"),
                class: CandidateClass::Ipv4Public,
                outcome: CandidateOutcome::NoResponse,
            }]
        } else {
            Vec::new()
        },
        input_key: true,
        input: InputLatency::default(),
        gamepad: None,
        gamepad_problem: None,
        can_host: true,
        device: None,
        video_paused: false,
    }
}

pub(crate) fn with_pad(status: GuestStatus, pad: GuestPad) -> GuestStatus {
    GuestStatus {
        gamepad: Some(pad),
        ..status
    }
}
