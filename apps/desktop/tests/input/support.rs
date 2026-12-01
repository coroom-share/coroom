use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::input::script::{InputScript, Step};
use coroom_session::input::{InputEvent, RecordingSink};
use coroom_session::latency::{InputLatency, LatencyLedger};
use coroom_session::loopback::{LoopbackConfig, NullSink};
use coroom_session::remote::{GuestStatus, RemoteSession};
use coroom_session::{GuestId, Permissions, Session, SessionState};

use crate::common::{Account, TestServer};

pub const LIMIT: Duration = Duration::from_secs(30);

static SERIAL: Mutex<()> = Mutex::new(());

pub fn serial() -> MutexGuard<'static, ()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn host(server: &TestServer, sink: &RecordingSink) -> RemoteSession {
    let account = server.config();
    let mut session = RemoteSession::host_with_sink(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(320, 180, 30)),
        EncoderSet::openh264(),
        LoopbackConfig {
            width: 320,
            height: 180,
            fps: 30,
            bitrate_kbps: 500,
            frames: None,
            yuv444: false,
            hdr: false,
        },
        Arc::new(LatencyLedger::new()),
        Box::new(sink.clone()),
    );
    session.start().expect("host start");
    session
}

pub fn guest(server: &TestServer, code: &str) -> RemoteSession {
    start_guest(server.config(), code)
}

pub fn start_guest(account: Account, code: &str) -> RemoteSession {
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        DecoderSet::openh264(),
        Box::new(NullSink),
        None,
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("guest start");
    session
}

pub fn wait_until(what: &str, limit: Duration, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + limit;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn room_code(host: &RemoteSession) -> String {
    let mut code = None;
    wait_until("the room", Duration::from_secs(10), || {
        assert!(!host.is_finished(), "{:?}", host.end_reason());
        code = host.room_code();
        code.is_some()
    });
    code.expect("code")
}

pub fn connected(host: &RemoteSession, guest: &RemoteSession, n: usize) -> GuestId {
    let mut id = None;
    wait_until("the guest connected with a key", LIMIT, || {
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
        let guests = host.guests();
        id = guests
            .get(n)
            .filter(|status| status.path.is_some() && status.input_key)
            .map(|status| status.guest);
        id.is_some() && guest.input().ready() && guest.state() == SessionState::Active
    });
    id.expect("id")
}

pub fn status(host: &RemoteSession, id: GuestId) -> GuestStatus {
    host.guests()
        .into_iter()
        .find(|status| status.guest == id)
        .expect("the guest is still in the room")
}

pub fn allow(
    host: &mut RemoteSession,
    guest: &RemoteSession,
    id: GuestId,
    permissions: Permissions,
) {
    host.set_permissions(id, permissions).expect("permissions");
    wait_until("the permissions on the guest", LIMIT, || {
        let allowed = guest.input().allowed();
        allowed.keyboard_mouse == permissions.keyboard_mouse
            && allowed.gamepad_slot == permissions.gamepad_slot
    });
}

pub fn script(steps: Vec<Step>) -> InputScript {
    InputScript { steps }
}

pub fn key(code: u16, pressed: bool) -> InputEvent {
    InputEvent::Key { code, pressed }
}

pub fn keys_of(events: &[InputEvent]) -> Vec<InputEvent> {
    events
        .iter()
        .copied()
        .filter(|event| matches!(event, InputEvent::Key { .. }))
        .collect()
}

pub fn assert_numbered_in_order(dxs: impl IntoIterator<Item = i32>) -> Vec<i64> {
    let mut sum = 0i64;
    let mut ns = Vec::new();
    for (index, dx) in dxs.into_iter().enumerate() {
        sum += i64::from(dx);
        let n = ((((8 * sum + 1) as f64).sqrt() - 1.0) / 2.0).round() as i64;
        assert!(
            n * (n + 1) / 2 == sum && ns.last().is_none_or(|&last| n > last),
            "move {index}: sum of dx = {sum} does not follow the previous ones ({:?})",
            ns.last()
        );
        ns.push(n);
    }
    ns
}

pub fn kbm() -> Permissions {
    Permissions {
        keyboard_mouse: true,
        ..Permissions::VIEW_ONLY
    }
}

pub fn print_latency(what: &str, latency: &InputLatency) {
    println!(
        "{what}: input latency p50 {:.3} ms, p95 {:.3} ms, p99 {:.3} ms, max {:.3} ms ({} \
         samples); {} events applied, {} dropped",
        latency.p50_us as f64 / 1000.0,
        latency.p95_us as f64 / 1000.0,
        latency.p99_us as f64 / 1000.0,
        latency.max_us as f64 / 1000.0,
        latency.samples,
        latency.applied,
        latency.dropped
    );
}
