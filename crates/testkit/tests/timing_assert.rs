use coroom_testkit::timing_assert;

#[test]
fn a_met_threshold_returns_true_and_reports_nothing() {
    assert!(timing_assert!(1 < 2, "never"));
    assert!(timing_assert!(2 > 1));
}

#[test]
fn the_documented_example_passes() {
    let p95_ms = 12.0;
    assert!(timing_assert!(p95_ms < 20.0, "p95 of {p95_ms} ms"));
}
