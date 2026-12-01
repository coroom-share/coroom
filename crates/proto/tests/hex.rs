use coroom_proto::hex::{decode, decode_array, encode};

#[test]
fn hex_round_trips() {
    assert_eq!(encode(&[0x00, 0x7f, 0xab, 0xff]), "007fabff");
    assert_eq!(decode("007FABff"), Some(vec![0x00, 0x7f, 0xab, 0xff]));
    assert_eq!(decode("0"), None);
    assert_eq!(decode("zz"), None);
    assert_eq!(decode_array::<2>("abcd"), Some([0xab, 0xcd]));
    assert_eq!(decode_array::<3>("abcd"), None);
}
