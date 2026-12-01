use coroom_proto::Alpn;
use std::collections::HashSet;

#[test]
fn alpn_identifiers_do_not_collide() {
    let unique: HashSet<&[u8]> = Alpn::ALL.iter().map(|alpn| alpn.as_bytes()).collect();
    assert_eq!(unique.len(), Alpn::ALL.len());
}

#[test]
fn alpn_values_match_the_specification() {
    assert_eq!(Alpn::Http3.as_bytes(), b"h3");
    assert_eq!(Alpn::P2p.as_bytes(), b"coroom-p2p/1");
}

#[test]
fn alpn_round_trips_through_bytes() {
    for alpn in Alpn::ALL {
        assert_eq!(Alpn::from_bytes(alpn.as_bytes()), Some(alpn));
    }
    assert_eq!(Alpn::from_bytes(b"h2"), None);
}

#[test]
fn alpn_fits_in_a_tls_protocol_name() {
    for alpn in Alpn::ALL {
        assert!((1..=255).contains(&alpn.as_bytes().len()));
    }
}
