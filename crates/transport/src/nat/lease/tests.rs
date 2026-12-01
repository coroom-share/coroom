use std::net::Ipv4Addr;

use super::{Failure, MappingOutcome, MappingProtocol, combine};

#[test]
fn failures_are_combined_into_one_outcome() {
    assert_eq!(
        combine([Failure::NoResponse, Failure::NoResponse].into_iter()),
        MappingOutcome::NoResponse
    );
    let refused = Failure::Refused {
        protocol: MappingProtocol::Upnp,
        error: "does not allow opening ports".to_owned(),
        external: Some(Ipv4Addr::new(203, 0, 113, 9)),
    };
    assert!(matches!(
        combine([Failure::NoResponse, refused].into_iter()),
        MappingOutcome::ExternalOnly {
            protocol: MappingProtocol::Upnp,
            ..
        }
    ));
    let both = [
        Failure::Refused {
            protocol: MappingProtocol::Pcp,
            error: "not authorized".to_owned(),
            external: None,
        },
        Failure::Refused {
            protocol: MappingProtocol::Upnp,
            error: "HTTP 500".to_owned(),
            external: None,
        },
    ];
    assert_eq!(
        combine(both.into_iter()),
        MappingOutcome::Refused("PCP: not authorized; UPnP: HTTP 500".to_owned())
    );
}
