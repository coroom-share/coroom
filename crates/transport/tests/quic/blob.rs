use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::common::{TIMEOUT, connected_pair};
use coroom_transport::bulk::BulkPacer;
use coroom_transport::proto::blob::{BlobRefusal, BlobReply, BlobRequest};
use coroom_transport::quic::{read_blob_frame, write_blob_frame, write_paced};
use coroom_transport::{EndpointOptions, PeerConnection};

fn payload(len: usize) -> Vec<u8> {
    (0..len as u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect()
}

async fn serve_one(host: PeerConnection, stored: Arc<Mutex<Vec<u8>>>) {
    let (mut send, mut recv) = host.accept_blob().await.expect("blob stream");
    let pacer = Mutex::new(BulkPacer::new(Instant::now()));
    match read_blob_frame::<BlobRequest>(&mut recv)
        .await
        .expect("request")
    {
        BlobRequest::Put { len, .. } => {
            let mut body = vec![0u8; len as usize];
            recv.read_exact(&mut body).await.expect("body");
            *stored.lock().expect("lock") = body;
            write_blob_frame(&mut send, &BlobReply::Stored, TIMEOUT)
                .await
                .expect("reply");
        }
        BlobRequest::Get { id } if id == [7; 16] => {
            let body = stored.lock().expect("lock").clone();
            let found = BlobReply::Found {
                len: body.len() as u32,
            };
            write_blob_frame(&mut send, &found, TIMEOUT)
                .await
                .expect("reply");
            write_paced(&host, &mut send, &body, &pacer, TIMEOUT, |_| {})
                .await
                .expect("body");
        }
        BlobRequest::Get { .. } => {
            write_blob_frame(
                &mut send,
                &BlobReply::Refused(BlobRefusal::Unknown),
                TIMEOUT,
            )
            .await
            .expect("reply");
        }
    }
    let _ = send.finish();
    let _ = send.stopped().await;
}

#[tokio::test]
async fn a_blob_goes_up_and_comes_back_on_its_own_streams() {
    let (_host, host_conn, _guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let stored = Arc::new(Mutex::new(Vec::new()));
    let data = payload(200_000);
    let pacer = Mutex::new(BulkPacer::new(Instant::now()));

    let serving = tokio::spawn(serve_one(host_conn.clone(), Arc::clone(&stored)));
    let (mut send, mut recv) = guest_conn.open_blob().await.expect("stream");
    assert_eq!(send.priority().expect("priority"), -1);
    let put = BlobRequest::Put {
        id: [7; 16],
        len: data.len() as u32,
    };
    write_blob_frame(&mut send, &put, TIMEOUT)
        .await
        .expect("request");
    let mut steps = Vec::new();
    write_paced(&guest_conn, &mut send, &data, &pacer, TIMEOUT, |sent| {
        steps.push(sent)
    })
    .await
    .expect("upload");
    assert!(steps.len() > 4, "{}", steps.len());
    assert!(steps.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(steps.last(), Some(&data.len()));
    let reply = tokio::time::timeout(TIMEOUT, read_blob_frame::<BlobReply>(&mut recv))
        .await
        .expect("in time")
        .expect("reply");
    assert_eq!(reply, BlobReply::Stored);
    serving.await.expect("served");
    assert_eq!(*stored.lock().expect("lock"), data);

    for (id, expected) in [([7; 16], Some(&data)), ([8; 16], None)] {
        let serving = tokio::spawn(serve_one(host_conn.clone(), Arc::clone(&stored)));
        let (mut send, mut recv) = guest_conn.open_blob().await.expect("stream");
        write_blob_frame(&mut send, &BlobRequest::Get { id }, TIMEOUT)
            .await
            .expect("request");
        let reply = tokio::time::timeout(TIMEOUT, read_blob_frame::<BlobReply>(&mut recv))
            .await
            .expect("in time")
            .expect("reply");
        match expected {
            Some(data) => {
                assert_eq!(
                    reply,
                    BlobReply::Found {
                        len: data.len() as u32
                    }
                );
                let mut body = vec![0u8; data.len()];
                tokio::time::timeout(TIMEOUT, recv.read_exact(&mut body))
                    .await
                    .expect("in time")
                    .expect("body");
                assert_eq!(&body, data);
            }
            None => assert_eq!(reply, BlobReply::Refused(BlobRefusal::Unknown)),
        }
        serving.await.expect("served");
    }
}

#[tokio::test]
async fn a_paced_write_keeps_to_its_ceiling() {
    let (_host, host_conn, _guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let reading = tokio::spawn(async move {
        let (_send, mut recv) = host_conn.accept_blob().await.expect("blob stream");
        let mut body = vec![0u8; 50_000];
        recv.read_exact(&mut body).await.expect("body");
        body
    });
    let mut pacer = BulkPacer::new(Instant::now());
    pacer.set_ceiling_kbps(400);
    let pacer = Mutex::new(pacer);
    let data = payload(50_000);
    let (mut send, _recv) = guest_conn.open_blob().await.expect("stream");
    let started = Instant::now();
    write_paced(&guest_conn, &mut send, &data, &pacer, TIMEOUT, |_| {})
        .await
        .expect("write");
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(900), "{took:?}");
    let body = tokio::time::timeout(TIMEOUT, reading)
        .await
        .expect("in time")
        .expect("task");
    assert_eq!(body, data);
}

#[tokio::test]
async fn blob_streams_nobody_takes_are_refused_instead_of_piling_up() {
    let (_host, _host_conn, _guest, guest_conn) =
        connected_pair(EndpointOptions::default(), None).await;
    let mut waiting = tokio::task::JoinSet::new();
    let mut held = Vec::new();
    for _ in 0..12 {
        let (mut send, mut recv) = guest_conn.open_blob().await.expect("stream");
        write_blob_frame(&mut send, &BlobRequest::Get { id: [1; 16] }, TIMEOUT)
            .await
            .expect("request");
        held.push(send);
        waiting.spawn(async move { read_blob_frame::<BlobReply>(&mut recv).await });
    }
    for _ in 0..4 {
        let refused = tokio::time::timeout(TIMEOUT, waiting.join_next())
            .await
            .expect("four streams are refused")
            .expect("a stream")
            .expect("task");
        assert!(refused.is_err(), "nobody answers, yet {refused:?}");
    }
    let more = tokio::time::timeout(Duration::from_millis(300), waiting.join_next()).await;
    assert!(more.is_err(), "the other eight wait to be taken: {more:?}");
    assert_eq!(waiting.len(), 8);
}
