use coroom_codec::BufferPool;

#[test]
fn buffers_come_back_with_the_right_length() {
    let pool = BufferPool::new(2);
    let mut a = pool.take(16);
    assert_eq!(a.len(), 16);
    a[0] = 7;
    pool.give(a);
    assert_eq!(pool.free_count(), 1);
    let b = pool.take(8);
    assert_eq!(b.len(), 8);
    assert_eq!(b[0], 7, "previous content is overwritten outside the pool");
    let c = pool.take(32);
    assert_eq!(
        (c.len(), c[0]),
        (32, 0),
        "without one that fits, a new zeroed one"
    );
    pool.give(b);
    pool.give(c);
    pool.give(vec![0; 64]);
    assert_eq!(pool.free_count(), 2, "keeps no more than its capacity");
    assert!(pool.take(64).len() == 64, "kept the large one");
}
