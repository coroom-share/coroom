mod presence;
mod rooms;

use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, oneshot};

use coroom_transport::proto::codec::FrameBuffer;
use coroom_transport::proto::signal::{SignalMessage, is_valid_room_code};

use super::session::read_message;
use super::state::{Account, SessionId};
use super::{DEV_NAME, Hub, MAX_SIGNAL_MESSAGE, SESSION_QUEUE, random_code};

const COMPUTER: &str = "Example computer";

fn account(user: Option<i64>, name: &str, device: &str) -> Account {
    Account {
        user,
        name: name.to_owned(),
        avatar: None,
        device_pk: None,
        device: device.to_owned(),
    }
}

fn session(hub: &Hub, user: Option<i64>) -> SessionId {
    let (tx, _rx) = mpsc::channel(SESSION_QUEUE);
    let (close, _closed) = oneshot::channel();
    let account = account(user, "Ana", COMPUTER);
    hub.register(tx, close, account).expect("session").0
}

fn session_on(hub: &Hub, user: i64, device: &str) -> (SessionId, mpsc::Receiver<SignalMessage>) {
    let (tx, rx) = mpsc::channel(SESSION_QUEUE);
    let (close, _closed) = oneshot::channel();
    let account = account(Some(user), "Ana", device);
    (hub.register(tx, close, account).expect("session").0, rx)
}

fn drain(rx: &mut mpsc::Receiver<SignalMessage>) -> Vec<SignalMessage> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("runtime")
        .block_on(future)
}

#[test]
fn room_codes_use_the_unambiguous_alphabet() {
    for _ in 0..100 {
        let code = random_code().expect("code");
        assert!(is_valid_room_code(&code), "{code}");
    }
}

#[test]
fn dev_accounts_have_no_user_and_skip_the_identity_check() {
    let dev = account(None, DEV_NAME, COMPUTER);
    assert_eq!(dev.user_id(), 0);
    assert!(Hub::check_identity(&dev, &[1; 32]).is_ok());
    let real = Account {
        device_pk: Some([2; 32]),
        ..account(Some(7), "Ana", COMPUTER)
    };
    assert_eq!(real.user_id(), 7);
    assert!(Hub::check_identity(&real, &[2; 32]).is_ok());
    assert!(Hub::check_identity(&real, &[1; 32]).is_err());
}

#[test]
fn an_oversized_signalling_message_ends_the_session() {
    block_on(async {
        let (mut client, server) = tokio::io::duplex(1024);
        let announced = (MAX_SIGNAL_MESSAGE as u32 + 1).to_be_bytes();
        client.write_all(&announced).await.expect("prefix");
        let mut reader = server;
        let mut buffer = FrameBuffer::with_max(MAX_SIGNAL_MESSAGE);
        let read = tokio::time::timeout(
            Duration::from_secs(1),
            read_message(&mut reader, &mut buffer),
        )
        .await
        .expect("without waiting for the body");
        assert!(read.is_none());
        assert!(buffer.pending() <= 4);
    });
}

#[test]
fn the_largest_signalling_messages_fit() {
    use coroom_transport::crypto::hpke::signed_pq_key;
    use coroom_transport::crypto::{Identity, KeyPackageBundle, RoomGroup};
    let host = Identity::generate().expect("identity");
    let mut group = RoomGroup::create(&host).expect("group");
    let mut largest = signed_pq_key(&host).expect("X-Wing key").len();
    for _ in 0..32 {
        let guest = Identity::generate().expect("identity");
        let (key_package, _bundle) = KeyPackageBundle::generate(&guest).expect("KeyPackage");
        largest = largest.max(key_package.len());
        let change = group.add_member(&key_package).expect("add");
        largest = largest.max(change.commit.len());
        largest = largest.max(change.welcome.as_ref().map_or(0, Vec::len));
    }
    println!("largest signalling message with 32 guests: {largest} B");
    assert!(largest * 4 < MAX_SIGNAL_MESSAGE, "{largest} B");
}
