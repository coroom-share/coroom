use super::*;

pub(crate) fn netem_active() -> bool {
    std::process::Command::new("tc")
        .args(["qdisc", "show", "dev", "lo"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).contains("netem"))
        .unwrap_or(false)
}

pub(crate) fn check_no_freezes(summary: &LatencySummary, guest: &RemoteSession) {
    print_gaps(guest.ledger(), Duration::from_millis(100));
    println!("{summary}");
    let gap = max_gap(guest.ledger());
    let bound = Duration::from_millis(200).mul_f64(common::load_factor());
    println!("largest gap between presentations: {gap:?} (bound {bound:?})");
    assert!(summary.frames_presented >= FRAMES, "{summary}");
    timing_assert!(
        gap <= bound,
        "gap of {gap:?} between presentations (bound {bound:?})"
    );
}

#[test]
pub(crate) fn c_netem_session_never_freezes() {
    if !netem_active() {
        eprintln!("no netem on lo: test skipped (see tools/netem.sh)");
        return;
    }
    let _serial = serial();
    let server = TestServer::start();
    let host = host(server.config());
    let code = room_code(&host);
    let guest = guest(server.config(), &code, Some(FRAMES));
    let (summary, guest, _host) = finish(guest, host);
    check_no_freezes(&summary, &guest);
    drop(server);
}

#[test]
pub(crate) fn c_lossy_link_session_never_freezes() {
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let port = std::net::UdpSocket::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .expect("free port")
        .port();
    let host_addr: SocketAddr = (std::net::Ipv4Addr::LOCALHOST, port).into();
    let proxy = server
        .runtime
        .block_on(UdpLossy::start(host_addr, LossyConfig::contract()))
        .expect("proxy");
    let mut host_config = server.config();
    host_config.bind = Some(host_addr);
    host_config.advertise_candidates = Some(vec![proxy.addr()]);
    let host = host(host_config);
    let code = room_code(&host);
    let mut guest_config = server.config();
    guest_config.advertise_candidates = Some(Vec::new());
    let guest = guest(guest_config, &code, Some(FRAMES));
    let (summary, guest, _host) = finish(guest, host);
    println!(
        "proxy: {} forwarded, {} lost",
        proxy.stats().forwarded(),
        proxy.stats().dropped()
    );
    assert!(proxy.stats().dropped() > 0, "the proxy lost datagrams");
    assert_eq!(
        summary.link.as_ref().map(|l| l.path.as_str()),
        Some("direct")
    );
    check_no_freezes(&summary, &guest);
    drop(server);
}
