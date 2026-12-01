use coroom_capture::SourceCounters;

#[test]
fn since_subtracts_and_never_underflows() {
    let before = SourceCounters {
        arrived: 10,
        empty: 3,
        paced_out: 4,
        repeated: 1,
    };
    let now = SourceCounters {
        arrived: 70,
        empty: 3,
        paced_out: 34,
        repeated: 0,
    };
    assert_eq!(
        now.since(before),
        SourceCounters {
            arrived: 60,
            empty: 0,
            paced_out: 30,
            repeated: 0,
        }
    );
}
