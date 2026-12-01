use coroom_transport::quic::{DEFAULT_MTU_UPPER_BOUND, INITIAL_MTU, mtu_upper_bound};

#[test]
fn the_mtu_probe_never_exceeds_the_adapter_nor_the_quinn_default() {
    assert_eq!(mtu_upper_bound(1500), DEFAULT_MTU_UPPER_BOUND);
    assert_eq!(mtu_upper_bound(1492), 1444);
    assert_eq!(mtu_upper_bound(1400), 1352);
    assert_eq!(mtu_upper_bound(1280), INITIAL_MTU);
    assert_eq!(mtu_upper_bound(0), INITIAL_MTU);
    assert_eq!(mtu_upper_bound(65_536), DEFAULT_MTU_UPPER_BOUND);
}
