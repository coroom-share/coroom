use super::CIPHER_SUITE;
use super::backend::EncryptionKey;
use super::encrypt::seal;

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn matches_the_rfc_9605_test_vector() {
    let base_key = hex("000102030405060708090a0b0c0d0e0f");
    let kid = 0x123;
    let ctr = 0x4567;
    let metadata = hex("4945544620534672616d65205747");
    let plaintext = hex("64726166742d696574662d736672616d652d656e63");
    let expected =
        hex("990123456794f509d36e9beacb0e261d99c7d1e972f1fed787d4049f17ca21353c1cc24d56ceabced279");
    let encryption = EncryptionKey::derive_from(CIPHER_SUITE, kid, &base_key).unwrap();
    let mut out = Vec::new();
    seal(&encryption, kid, ctr, &metadata, &plaintext, &mut out).unwrap();
    let header_len = 5;
    let mut sframe = out[..header_len].to_vec();
    sframe.extend_from_slice(&out[header_len + metadata.len()..]);
    assert_eq!(sframe, expected);
}
