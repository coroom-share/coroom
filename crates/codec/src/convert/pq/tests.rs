use super::*;

#[test]
fn pq_table_follows_the_curve() {
    let table = PqTable::get();
    let mut worst = 0.0f32;
    let mut nits = 1e-4f32;
    while nits <= 10_000.0 {
        let exact = pq_from_nits(nits);
        worst = worst.max((table.encode(nits) - exact).abs());
        nits *= 1.003;
    }
    assert!(worst * 876.0 < 0.1, "maximum error {worst}");
    assert_eq!(table.encode(-1.0), table.encode(0.0));
    assert_eq!(table.encode(f32::NAN), table.encode(0.0));
    assert!((table.encode(20_000.0) - 1.0).abs() < 1e-6);
}
