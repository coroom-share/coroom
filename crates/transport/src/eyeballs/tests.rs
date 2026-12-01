use super::*;

fn addr(text: &str) -> SocketAddr {
    text.parse().expect("address")
}

#[test]
fn families_alternate_starting_with_the_first() {
    let sorted = interleave(vec![
        addr("[::1]:4433"),
        addr("[::2]:4433"),
        addr("127.0.0.1:4433"),
    ]);
    assert_eq!(
        sorted,
        vec![
            addr("[::1]:4433"),
            addr("127.0.0.1:4433"),
            addr("[::2]:4433")
        ]
    );
    assert_eq!(interleave(Vec::new()), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn a_silent_first_address_does_not_hold_up_the_second() {
    let silent = addr("[::1]:4433");
    let start = tokio::time::Instant::now();
    let connected = first_to_connect(
        "silent.example",
        vec![silent, addr("127.0.0.1:4433")],
        |target| {
            Box::pin(async move {
                if target == silent {
                    std::future::pending::<()>().await;
                }
                Ok(target)
            })
        },
    )
    .await;
    assert_eq!(connected.ok(), Some(addr("127.0.0.1:4433")));
    assert_eq!(start.elapsed(), ATTEMPT_DELAY);
}

#[tokio::test(start_paused = true)]
async fn a_failed_attempt_starts_the_next_at_once() {
    let start = tokio::time::Instant::now();
    let refused = addr("[::1]:4433");
    let connected = first_to_connect(
        "refused.example",
        vec![refused, addr("127.0.0.1:4433")],
        |target| {
            Box::pin(async move {
                if target == refused {
                    return Err(TransportError::Unreachable);
                }
                Ok(target)
            })
        },
    )
    .await;
    assert_eq!(connected.ok(), Some(addr("127.0.0.1:4433")));
    assert_eq!(start.elapsed(), Duration::ZERO);

    let all_fail = first_to_connect(
        "down.example",
        vec![addr("[::1]:1"), addr("127.0.0.1:1")],
        |_| Box::pin(async { Err::<(), _>(TransportError::Timeout("test")) }),
    )
    .await;
    assert!(matches!(all_fail, Err(TransportError::Timeout("test"))));
    let none = first_to_connect("none.example", Vec::new(), |_| Box::pin(async { Ok(()) })).await;
    assert!(matches!(none, Err(TransportError::Unreachable)));
}

#[test]
fn the_winners_file_reads_back() {
    let dir = std::env::temp_dir().join(format!("coroom-eyeballs-{}", std::process::id()));
    let path = dir.join("addresses");
    let winners = HashMap::from([
        (
            ("coroom.example.com".to_owned(), 4433),
            "127.0.0.1".parse().expect("ip"),
        ),
        (("localhost".to_owned(), 8443), "::1".parse().expect("ip")),
    ]);
    store_winners(&path, &winners).expect("store");
    let text = std::fs::read_to_string(&path).expect("read");
    let read: HashMap<_, _> = parse_winners(&format!("{text}broken line\n"))
        .into_iter()
        .collect();
    assert_eq!(read, winners);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(start_paused = true)]
async fn the_next_connection_starts_with_the_last_winner() {
    let silent = addr("[::1]:4433");
    let addrs = vec![silent, addr("127.0.0.1:4433")];
    let connect = || {
        first_to_connect("winner.example", addrs.clone(), |target| {
            Box::pin(async move {
                if target == silent {
                    std::future::pending::<()>().await;
                }
                Ok(target)
            })
        })
    };
    let start = tokio::time::Instant::now();
    assert_eq!(connect().await.ok(), Some(addr("127.0.0.1:4433")));
    assert_eq!(start.elapsed(), ATTEMPT_DELAY);
    let again = tokio::time::Instant::now();
    assert_eq!(connect().await.ok(), Some(addr("127.0.0.1:4433")));
    assert_eq!(again.elapsed(), Duration::ZERO);
    assert_eq!(
        prefer_last_winner("other.example", addrs.clone()),
        addrs.clone()
    );
    assert_eq!(
        prefer_last_winner("winner.example", vec![addr("[::1]:1"), addr("127.0.0.1:1")]),
        vec![addr("[::1]:1"), addr("127.0.0.1:1")]
    );
}
