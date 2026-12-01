use std::net::SocketAddr;

use super::Endpoints;

#[tokio::test]
async fn the_probe_reuses_one_client_endpoint_per_family() {
    let mut endpoints = Endpoints::default();
    let v4: SocketAddr = ([127, 0, 0, 1], 4433).into();
    let first = endpoints
        .for_addr(v4)
        .and_then(|endpoint| endpoint.local_addr().ok())
        .expect("IPv4 endpoint");
    let again = endpoints
        .for_addr(v4)
        .and_then(|endpoint| endpoint.local_addr().ok())
        .expect("IPv4 endpoint");
    assert_eq!(first, again, "the same socket");
    assert!(endpoints.v6.is_none(), "IPv6 only when needed");
}
