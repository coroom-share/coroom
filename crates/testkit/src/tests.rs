use super::record;

#[test]
fn a_missed_threshold_is_one_report_line() {
    let report = std::env::temp_dir().join(format!("coroom-timing-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&report);
    record(Some(&report), false, "a.rs", 7, "p95 of 3 ms\nwith a break");
    record(Some(&report), false, "b.rs", 9, "another");
    let written = std::fs::read_to_string(&report).expect("report");
    let _ = std::fs::remove_file(&report);
    let lines: Vec<&str> = written.lines().collect();
    assert_eq!(lines.len(), 2, "{written}");
    let fields: Vec<&str> = lines[0].split('\t').collect();
    assert_eq!(fields[0], "a.rs:7");
    assert!(
        fields[1].contains("a_missed_threshold_is_one_report_line"),
        "{written}"
    );
    assert_eq!(fields[2], "p95 of 3 ms with a break");
}

#[test]
#[should_panic(expected = "timing threshold exceeded at c.rs:1")]
fn strict_mode_fails_the_test() {
    record(None, true, "c.rs", 1, "slow");
}
