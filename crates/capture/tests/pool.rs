use coroom_capture::pool::{POOL_CAPACITY, free_count, give, take};

#[test]
fn buffers_are_reused_with_the_requested_length() {
    let before = free_count();
    let mut a = take(4096);
    a[0] = 9;
    give(a);
    assert_eq!(free_count(), before + 1);
    let b = take(4096);
    assert_eq!((b.len(), b[0]), (4096, 9), "the same buffer, not refilled");
    let c = take(8192);
    assert_eq!(
        (c.len(), c[0]),
        (8192, 0),
        "without one that fits, a new zeroed one"
    );
    give(b);
    give(c);
    assert!(free_count() <= POOL_CAPACITY);
}
