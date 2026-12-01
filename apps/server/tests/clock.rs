use coroom_server::clock::{
    DAY, civil_from_days, day_label, days_from_civil, month_label, month_range, parse_month,
    rfc3339,
};

#[test]
fn civil_dates_round_trip() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2000, 2, 29), 11_016);
    for day in [-1000, 0, 11_016, 19_000, 20_738, 50_000] {
        let (y, m, d) = civil_from_days(day);
        assert_eq!(days_from_civil(y, m, d), day, "{day}");
    }
}

#[test]
fn labels_and_ranges() {
    let day = days_from_civil(2026, 10, 12);
    assert_eq!(day_label(day), "2026-10-12");
    assert_eq!(month_label(day), "2026-10");
    let (first, last) = month_range(day);
    assert_eq!(day_label(first), "2026-10-01");
    assert_eq!(day_label(last), "2026-10-31");
    let (first, last) = month_range(days_from_civil(2028, 2, 10));
    assert_eq!(
        (day_label(first), day_label(last)),
        ("2028-02-01".into(), "2028-02-29".into())
    );
    assert_eq!(parse_month("2026-10"), Some(first_of(2026, 10)));
    assert_eq!(parse_month("2026-13"), None);
    assert_eq!(parse_month("26-1"), None);
    assert_eq!(rfc3339(day * DAY + 3600 + 61), "2026-10-12T01:01:01Z");
}

fn first_of(year: i64, month: u32) -> i64 {
    days_from_civil(year, month, 1)
}
