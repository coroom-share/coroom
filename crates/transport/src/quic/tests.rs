use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;

use super::config::path_mtu_upper_bound;
use super::datagrams::DatagramQueue;
use super::{DEFAULT_MTU_UPPER_BOUND, INITIAL_MTU};

#[test]
fn a_relayed_connection_leaves_room_for_the_relay_header() {
    assert_eq!(path_mtu_upper_bound(Some(1352), false), Some(1352));
    assert_eq!(path_mtu_upper_bound(None, false), None);
    let header = coroom_proto::relay::DATA_HEADER as u16;
    assert_eq!(path_mtu_upper_bound(Some(1352), true), Some(1352 - header));
    assert_eq!(
        path_mtu_upper_bound(None, true),
        Some(DEFAULT_MTU_UPPER_BOUND - header)
    );
    assert_eq!(
        path_mtu_upper_bound(Some(INITIAL_MTU), true),
        Some(INITIAL_MTU)
    );
}

#[test]
fn the_blocking_reader_waits_times_out_and_sees_the_close() {
    let queue = Arc::new(DatagramQueue::default());
    assert_eq!(queue.pop_blocking(Duration::from_millis(5)), Ok(None));
    let writer = Arc::clone(&queue);
    let sent = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        writer.push(Bytes::from_static(b"audio"), Instant::now());
    });
    let started = Instant::now();
    let got = queue.pop_blocking(Duration::from_secs(5));
    assert_eq!(got, Ok(Some(Bytes::from_static(b"audio"))));
    let waited = started.elapsed();
    coroom_testkit::timing_assert!(waited < Duration::from_secs(2), "woke up after {waited:?}");
    sent.join().unwrap();
    queue.push(Bytes::from_static(b"left"), Instant::now());
    queue.close();
    assert_eq!(
        queue.pop_blocking(Duration::from_millis(5)),
        Ok(Some(Bytes::from_static(b"left")))
    );
    assert_eq!(queue.pop_blocking(Duration::from_millis(5)), Err(()));
}

#[test]
fn grown_socket_buffers_are_never_below_the_usual_request() {
    let usual = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, None).unwrap();
    usual.set_recv_buffer_size(super::SOCKET_BUFFER).unwrap();
    let grown = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::DGRAM, None).unwrap();
    super::grow_socket_buffers(&grown);
    assert!(grown.recv_buffer_size().unwrap() >= usual.recv_buffer_size().unwrap());
}
