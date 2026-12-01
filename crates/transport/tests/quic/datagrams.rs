use bytes::Bytes;

use crate::common::{TIMEOUT, connected_pair};
use coroom_transport::EndpointOptions;
use coroom_transport::proto::input::{datagram_header, stream_preamble};

#[tokio::test]
async fn input_datagrams_and_streams_are_kept_apart_from_media() {
    let (_host, host_conn, _guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    for i in 0..20u8 {
        let mut input = datagram_header(0xabcd).to_vec();
        input.push(i);
        guest_conn
            .send_datagram(Bytes::from(input))
            .expect("input datagram");
        guest_conn
            .send_datagram(Bytes::from(vec![0x02, 0x00, i]))
            .expect("media datagram");
        let track = if i % 2 == 0 { 0x01 } else { 0x02 };
        guest_conn
            .send_datagram(Bytes::from(vec![0x02, track, i]))
            .expect("audio datagram");
    }
    for i in 0..20u8 {
        let input = tokio::time::timeout(TIMEOUT, host_conn.read_input_datagram())
            .await
            .expect("in time")
            .expect("input");
        assert_eq!(input.last(), Some(&i));
        assert_eq!(input[1], 3, "input track");
        let media = tokio::time::timeout(TIMEOUT, host_conn.read_datagram())
            .await
            .expect("in time")
            .expect("media");
        assert_eq!(&media[..], &[0x02, 0x00, i]);
        let audio = tokio::time::timeout(TIMEOUT, host_conn.read_audio_datagram())
            .await
            .expect("in time")
            .expect("audio");
        assert_eq!((audio[1], audio[2]), (if i % 2 == 0 { 1 } else { 2 }, i));
    }
    assert_eq!(host_conn.datagrams_dropped(), (0, 0));
    assert_eq!(host_conn.audio_datagrams_dropped(), 0);

    let accept = {
        let host_conn = host_conn.clone();
        tokio::spawn(async move { host_conn.accept_input().await })
    };
    let (mut send, _recv) = guest_conn.open_input().await.expect("input stream");
    send.write_all(&stream_preamble(0xabcd))
        .await
        .expect("preamble");
    let (_send, mut recv) = tokio::time::timeout(TIMEOUT, accept)
        .await
        .expect("in time")
        .expect("task")
        .expect("stream");
    let mut preamble = [0u8; 5];
    recv.read_exact(&mut preamble).await.expect("preamble");
    assert_eq!(preamble, stream_preamble(0xabcd));

    guest_conn.close("end");
    let closed = tokio::time::timeout(TIMEOUT, host_conn.read_input_datagram())
        .await
        .expect("in time");
    assert!(closed.is_err());
    assert!(
        tokio::time::timeout(TIMEOUT, host_conn.read_datagram())
            .await
            .expect("in time")
            .is_err()
    );
    assert!(
        tokio::time::timeout(TIMEOUT, host_conn.read_audio_datagram())
            .await
            .expect("in time")
            .is_err()
    );
}
