use coroom_transport::crypto::Identity;
use coroom_transport::tls::{ed25519_key_from_spki, provider_for, spki_from_ed25519_key};

#[test]
fn chacha20_leads_only_without_aes_hardware() {
    let first = |aes| provider_for(aes).cipher_suites[0].suite();
    assert_eq!(first(true), rustls::CipherSuite::TLS13_AES_256_GCM_SHA384);
    assert_eq!(
        first(false),
        rustls::CipherSuite::TLS13_CHACHA20_POLY1305_SHA256
    );
    let mut accelerated = provider_for(true).cipher_suites.clone();
    let mut software = provider_for(false).cipher_suites.clone();
    accelerated.sort_by_key(|suite| u16::from(suite.suite()));
    software.sort_by_key(|suite| u16::from(suite.suite()));
    assert_eq!(accelerated, software, "same suites, another order");
}

#[test]
fn spki_round_trips_the_public_key() {
    let identity = Identity::generate().expect("identity");
    let spki = spki_from_ed25519_key(&identity.public_key());
    assert_eq!(spki.len(), 44);
    assert_eq!(ed25519_key_from_spki(&spki), Some(identity.public_key()));
    assert_eq!(ed25519_key_from_spki(&spki[..43]), None);
    let mut other = spki.clone();
    other[6] ^= 1;
    assert_eq!(ed25519_key_from_spki(&other), None);
}
