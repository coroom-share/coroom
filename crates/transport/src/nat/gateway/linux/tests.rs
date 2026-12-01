use std::net::Ipv4Addr;

use super::parse_proc_route;

#[test]
fn the_default_route_is_read_from_proc() {
    let text = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                eth0\t00000000\t0100000A\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
                eth0\t0000000A\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
    let expected = Ipv4Addr::from(0x0100_000Au32.to_ne_bytes());
    assert_eq!(
        parse_proc_route(text),
        Some((expected, "eth0".to_owned())),
        "the lowest metric, with its interface"
    );
    assert_eq!(parse_proc_route("Iface\tDestination\n"), None);
}
