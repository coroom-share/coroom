use super::*;

#[test]
fn the_filter_changes_while_mixing() {
    let fake = Arc::new(Fake::default());
    let mut source = AppMixSource::new(
        Arc::clone(&fake) as Arc<dyn AppBackend>,
        AppFilter::Only(vec!["game".into()]),
    );
    source.start(&AudioConfig::game()).expect("start");
    let open = |source: &AppMixSource| {
        let mut streams: Vec<String> = source.taps.lock().unwrap().keys().cloned().collect();
        streams.sort();
        streams
    };
    assert_eq!(open(&source), ["a"]);
    assert!(source.set_app_filter(&AppFilter::Only(vec!["voice".into()])));
    let started = Instant::now();
    while open(&source) != ["b"] {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the new filter is not applied: {:?}",
            open(&source)
        );
        thread::sleep(Duration::from_millis(5));
    }
    let elapsed = started.elapsed();
    coroom_testkit::timing_assert!(
        elapsed < RESCAN / 2,
        "the filter took {elapsed:?} to apply: it seems to have waited for the next pass"
    );
    assert!(source.describe().contains("only voice"));
    let mut frame = Vec::new();
    source.read(&mut frame).expect("the mix goes on");
}
