use super::wire::{
    FRAME_SETTINGS, client_settings, get_varint, put_varint, server_supports_webtransport,
};

#[test]
fn varints_round_trip() {
    for value in [
        0,
        37,
        63,
        64,
        15_293,
        16_383,
        16_384,
        494_878_333,
        (1 << 30) - 1,
        1 << 30,
        (1 << 62) - 1,
    ] {
        let mut out = Vec::new();
        put_varint(&mut out, value);
        assert_eq!(get_varint(&out), Some((value, out.len())), "{value}");
    }
    assert_eq!(
        get_varint(&[0x9d, 0x7f, 0x3e, 0x7d]),
        Some((494_878_333, 4))
    );
    assert_eq!(get_varint(&[0x7b, 0xbd]), Some((15_293, 2)));
    assert_eq!(get_varint(&[0x40]), None);
}

#[test]
fn settings_announce_webtransport() {
    let settings = client_settings();
    assert_eq!(settings[0], 0x00, "control stream");
    let (kind, used) = get_varint(&settings[1..]).expect("type");
    assert_eq!(kind, FRAME_SETTINGS);
    let (len, used2) = get_varint(&settings[1 + used..]).expect("length");
    let payload = &settings[1 + used + used2..];
    assert_eq!(payload.len() as u64, len);
    assert!(server_supports_webtransport(payload));
    assert!(!server_supports_webtransport(&[0x01, 0x00]));
}
