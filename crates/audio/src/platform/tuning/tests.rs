use super::*;

#[test]
fn the_buffer_starts_at_one_burst_and_grows_only_on_new_xruns() {
    let mut tuner = BufferTuner::new(96, 960, 1920);
    assert_eq!(tuner.size(), 96);
    assert_eq!(tuner.observe(0), None);
    assert_eq!(tuner.observe(1), Some(192));
    assert_eq!(tuner.observe(1), None);
    assert_eq!(tuner.observe(5), Some(288));
    assert_eq!(tuner.size(), 288);
}

#[test]
fn the_buffer_never_passes_the_capacity() {
    let mut tuner = BufferTuner::new(192, 400, 0);
    assert_eq!(tuner.observe(1), Some(384));
    assert_eq!(tuner.observe(2), Some(400));
    assert_eq!(tuner.observe(3), None);
    assert_eq!(tuner.size(), 400);
}

#[test]
fn the_granted_size_is_what_counts() {
    let mut tuner = BufferTuner::new(96, 1000, 0);
    tuner.granted(192);
    assert_eq!(tuner.size(), 192);
    assert_eq!(tuner.observe(1), Some(288));
    tuner.granted(0);
    assert_eq!(tuner.size(), 288);
}

#[test]
fn without_a_burst_the_current_buffer_is_the_step_and_no_capacity_is_unbounded() {
    let mut tuner = BufferTuner::new(0, 0, 240);
    assert_eq!(tuner.size(), 240);
    assert_eq!(tuner.observe(1), Some(480));
}

#[test]
fn output_frames_are_presented_after_what_is_already_queued() {
    let stamp_ns = 5_000_000_000;
    let delay = time_until_presented(1_000, stamp_ns, 1_480, stamp_ns, 48_000);
    assert_eq!(delay, Some(Duration::from_millis(10)));
    let delay = time_until_presented(1_000, stamp_ns, 1_480, stamp_ns + 4_000_000, 48_000);
    assert_eq!(delay, Some(Duration::from_millis(6)));
    let late = time_until_presented(1_000, stamp_ns, 1_000, stamp_ns + 1_000_000, 48_000);
    assert_eq!(late, Some(Duration::ZERO));
    assert_eq!(time_until_presented(0, 0, 1, 0, 0), None);
}

#[test]
fn input_frames_are_dated_from_the_device_stamp() {
    let stamp_ns = 2_000_000_000;
    let age = time_since_captured(9_600, stamp_ns, 9_120, stamp_ns, 48_000);
    assert_eq!(age, Some(Duration::from_millis(10)));
    let age = time_since_captured(9_600, stamp_ns, 9_600, stamp_ns + 3_000_000, 48_000);
    assert_eq!(age, Some(Duration::from_millis(3)));
    let ahead = time_since_captured(9_600, stamp_ns, 10_080, stamp_ns, 48_000);
    assert_eq!(ahead, Some(Duration::ZERO));
}

#[test]
fn a_capture_backlog_is_trimmed_to_two_frames() {
    assert_eq!(capture_backlog(0, 480), 0);
    assert_eq!(capture_backlog(-5, 480), 0);
    assert_eq!(capture_backlog(1_440, 480), 0);
    assert_eq!(capture_backlog(1_441, 480), 481);
    assert_eq!(capture_backlog(4_800, 480), 3_840);
    assert_eq!(capture_backlog(100, 0), 0);
}

#[test]
fn aaudio_counts_are_frames_and_negatives_are_errors() {
    assert_eq!(frames_or_error(0), Ok(0));
    assert_eq!(frames_or_error(480), Ok(480));
    assert_eq!(frames_or_error(-899), Err(-899));
}

#[test]
fn android_device_ids_are_positive_numbers() {
    assert_eq!(parse_device_id("12"), Some(12));
    assert_eq!(parse_device_id(" 7 "), Some(7));
    assert_eq!(parse_device_id("0"), None);
    assert_eq!(parse_device_id("-3"), None);
    assert_eq!(parse_device_id("headphones"), None);
}
