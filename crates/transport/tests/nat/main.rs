use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::sync::mpsc;

use coroom_transport::nat::{Mapper, MappingOutcome};

mod fake_upnp;
mod inspect;
mod pmp;
mod upnp;

const EXTERNAL: Ipv4Addr = Ipv4Addr::new(203, 0, 113, 9);
const INTERNAL_PORT: u16 = 47_000;
const TIMEOUT: Duration = Duration::from_secs(20);

fn v4(addr: SocketAddr) -> SocketAddrV4 {
    match addr {
        SocketAddr::V4(addr) => addr,
        SocketAddr::V6(_) => panic!("expected IPv4"),
    }
}

fn closed_udp_port() -> SocketAddrV4 {
    let socket = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("socket");
    v4(socket.local_addr().expect("address"))
}

async fn udp_server(
    reply: impl Fn(&[u8]) -> Option<Vec<u8>> + Send + 'static,
) -> (SocketAddrV4, mpsc::UnboundedReceiver<Vec<u8>>) {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("router socket");
    let addr = v4(socket.local_addr().expect("address"));
    let (log, requests) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut buf = [0u8; 256];
        while let Ok((n, from)) = socket.recv_from(&mut buf).await {
            let request = buf[..n].to_vec();
            if let Some(answer) = reply(&request) {
                let _ = socket.send_to(&answer, from).await;
            }
            let _ = log.send(request);
        }
    });
    (addr, requests)
}

async fn wait_for(
    requests: &mut mpsc::UnboundedReceiver<Vec<u8>>,
    what: &str,
    accept: impl Fn(&[u8]) -> bool,
) -> Vec<u8> {
    tokio::time::timeout(TIMEOUT, async {
        loop {
            let request = requests.recv().await.expect("server alive");
            if accept(&request) {
                return request;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what} did not arrive"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d_without_any_answer_the_report_says_so() {
    let mapper = Mapper::new()
        .with_gateway(closed_udp_port())
        .with_ssdp(closed_udp_port())
        .with_timeout(Duration::from_millis(400));
    let started = std::time::Instant::now();
    let mapping = mapper.map(INTERNAL_PORT).await;
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
    coroom_testkit::timing_assert!(
        elapsed < Duration::from_secs(2),
        "no answer took {elapsed:?}"
    );
    assert_eq!(mapping.report().outcome, MappingOutcome::NoResponse);
    assert!(mapping.mapping().is_none());
    assert!(
        mapping
            .report()
            .to_string()
            .contains("did not answer UPnP, NAT-PMP or PCP"),
        "{}",
        mapping.report()
    );
}
