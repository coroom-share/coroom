use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::LatencyLedger;
use coroom_session::loopback::LoopbackConfig;
use coroom_session::remote::RemoteSession;
use coroom_transport::lossy::{LossyConfig, UdpLossy};

use crate::common::{Account, TestServer};
use crate::watch::{Seen, SeenSink};

pub fn config(width: u32, height: u32, fps: u32, kbps: u32) -> LoopbackConfig {
    LoopbackConfig {
        width,
        height,
        fps,
        bitrate_kbps: kbps,
        frames: None,
        yuv444: false,
        hdr: false,
    }
}

pub fn host(
    account: Account,
    width: u32,
    height: u32,
    fps: u32,
    encoders: EncoderSet,
) -> RemoteSession {
    let mut session = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(width, height, fps)),
        encoders,
        config(width, height, fps, 20_000),
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("host start");
    session
}

pub fn try_host(
    account: Account,
    width: u32,
    height: u32,
    fps: u32,
) -> Result<RemoteSession, String> {
    let mut session = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(width, height, fps)),
        EncoderSet::probe(),
        config(width, height, fps, 20_000),
        Arc::new(LatencyLedger::new()),
    );
    session
        .start()
        .map_err(|err| format!("host start: {err}"))?;
    Ok(session)
}

pub fn guest(
    account: Account,
    code: &str,
    frames: Option<u64>,
    decoders: DecoderSet,
    seen: &Seen,
) -> RemoteSession {
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        decoders,
        Box::new(SeenSink(seen.clone())),
        frames,
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("guest start");
    session
}

pub fn room_code(host: &RemoteSession) -> Result<String, String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(code) = host.room_code() {
            return Ok(code);
        }
        if host.is_finished() {
            return Err(format!("the host finished: {:?}", host.end_reason()));
        }
        if Instant::now() > deadline {
            return Err("no room code in 20 s".to_owned());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn behind_proxy(server: &TestServer, config: LossyConfig) -> (UdpLossy, Account) {
    let port = UdpSocket::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .expect("free port")
        .port();
    let host_addr: SocketAddr = (Ipv4Addr::LOCALHOST, port).into();
    let proxy = server
        .runtime
        .block_on(UdpLossy::start(host_addr, config))
        .expect("proxy");
    let mut account = server.config();
    account.bind = Some(host_addr);
    account.advertise_candidates = Some(vec![proxy.addr()]);
    (proxy, account)
}

pub fn without_candidates(server: &TestServer) -> Account {
    let mut account = server.config();
    account.advertise_candidates = Some(Vec::new());
    account
}
