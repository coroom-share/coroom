mod literals;

use std::collections::HashSet;

use super::*;

#[test]
fn every_label_is_unique() {
    let labels = labels();
    let mut seen = HashSet::new();
    for label in &labels {
        assert!(
            seen.insert(label.bytes),
            "the label of {} is repeated: {:?}",
            label.name,
            String::from_utf8_lossy(label.bytes)
        );
        assert!(!label.bytes.is_empty(), "{} is empty", label.name);
    }
}

#[test]
fn labels_of_the_same_secret_are_prefix_free() {
    let labels = labels();
    for a in &labels {
        for b in &labels {
            if a.name == b.name || a.secret.is_none() || a.secret != b.secret || a.kind != b.kind {
                continue;
            }
            assert!(
                !b.bytes.starts_with(a.bytes),
                "{} is a prefix of {}",
                a.name,
                b.name
            );
        }
    }
}

#[test]
fn signature_domains_are_pairwise_disjoint() {
    for (i, a) in SIGNATURE_DOMAINS.iter().enumerate() {
        for b in &SIGNATURE_DOMAINS[i + 1..] {
            assert!(a.disjoint(b), "{} and {} overlap", a.name, b.name);
        }
    }
}

#[test]
fn real_signed_messages_fall_in_exactly_one_domain() {
    let identity = crate::Identity::generate().expect("identity");
    let mut messages: Vec<(&str, Vec<u8>)> = Vec::new();
    #[cfg(feature = "pq")]
    {
        let signed = hpke::signed_pq_key(&identity).expect("X-Wing");
        messages.push((
            "signed X-Wing key",
            hpke::pq_key_message(&identity.public_key(), &signed[..1216]),
        ));
        let peer = crate::Identity::generate().expect("peer");
        let info = b"coroom input v1\0ABC234";
        let hpke_info = hpke::pairwise_info(&identity.public_key(), &peer.public_key(), info);
        messages.push((
            "X25519 pairwise offer",
            hpke::offer_message(hpke::Kem::X25519, &hpke_info, &[7; 32]),
        ));
        messages.push((
            "X-Wing pairwise offer",
            hpke::offer_message(hpke::Kem::XWing, &hpke_info, &[7; 1120]),
        ));
    }
    #[cfg(feature = "pq-sign")]
    messages.push((
        "hybrid signature (pq-sign)",
        crate::hybrid::hybrid_message(b"m"),
    ));
    let mut host_challenge = b"coroom.example.com".to_vec();
    host_challenge.extend_from_slice(&[0xab; DEVICE_CHALLENGE_LENGTH]);
    messages.push(("device challenge", host_challenge));
    let mut tls = vec![0x20; 64];
    tls.extend_from_slice(b"TLS 1.3, server CertificateVerify\0");
    tls.extend_from_slice(&[0; 32]);
    messages.push(("TLS 1.3 CertificateVerify", tls));
    for (name, message) in &messages {
        let matching: Vec<&str> = SIGNATURE_DOMAINS
            .iter()
            .filter(|domain| domain.admits(message))
            .map(|domain| domain.name)
            .collect();
        assert_eq!(matching, vec![*name], "{name}");
    }
}
