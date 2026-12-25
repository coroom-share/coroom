use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::runtime::Builder;

use super::super::turn::Turns;
use super::id;

#[test]
fn uploads_go_in_the_order_they_were_asked_for() {
    let runtime = Builder::new_multi_thread()
        .worker_threads(4)
        .enable_time()
        .build()
        .expect("runtime");
    let turns = Arc::new(Turns::default());
    let order = Arc::new(Mutex::new(Vec::new()));
    let mut tasks = Vec::new();
    for round in 0..50u8 {
        order.lock().expect("order").clear();
        let first = turns.take(id(0));
        for n in 1..=8u8 {
            let turn = turns.take(id(n));
            let order = Arc::clone(&order);
            tasks.push(runtime.spawn(async move {
                turn.come().await;
                order.lock().expect("order").push(n);
                tokio::task::yield_now().await;
            }));
        }
        let cancelled = tasks.remove(3);
        cancelled.abort();
        drop(first);
        runtime.block_on(async {
            let _ = cancelled.await;
            for task in tasks.drain(..) {
                tokio::time::timeout(Duration::from_secs(20), task)
                    .await
                    .expect("every upload gets its turn")
                    .expect("no panic");
            }
        });
        let went = order.lock().expect("order").clone();
        let kept: Vec<u8> = went.iter().copied().filter(|n| *n != 4).collect();
        assert_eq!(kept, [1, 2, 3, 5, 6, 7, 8], "round {round}: {went:?}");
    }
}
