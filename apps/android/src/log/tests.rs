use super::*;

#[test]
fn the_previous_run_is_kept_and_the_size_is_capped() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = log_path(dir.path());
    assert!(files(dir.path()).is_empty(), "no log yet");
    {
        let log = LogFile::create(&path, 64).expect("log");
        log.make_writer().write_all(b"first run\n").expect("write");
    }
    let log = LogFile::create(&path, 64).expect("log");
    let previous = fs::read_to_string(previous_path(&path)).expect("previous");
    assert_eq!(previous, "first run\n");
    assert_eq!(fs::read_to_string(&path).expect("current"), "");
    assert_eq!(files(dir.path()), vec![previous_path(&path)]);
    let line = [b'x'; 40];
    log.make_writer().write_all(&line).expect("write");
    assert_eq!(files(dir.path()), vec![path.clone(), previous_path(&path)]);
    log.make_writer().write_all(&line).expect("write");
    assert_eq!(fs::read(&path).expect("current").len(), 40);
    assert_eq!(fs::read(previous_path(&path)).expect("previous").len(), 40);
}

#[test]
fn the_file_filter_keeps_coroom_info_and_other_warnings() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = log_path(dir.path());
    let file = LogFile::create(&path, MAX_LOG_BYTES).expect("log");
    let subscriber = tracing_subscriber::registry().with(
        fmt::layer()
            .with_writer(file)
            .with_ansi(false)
            .with_filter(EnvFilter::new(FILE_FILTER)),
    );
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(target: "coroom::stats", "guest: receives 60.0 fps");
        tracing::info!(target: "coroom_transport::quic", recv = 1, "UDP socket buffers");
        tracing::info!(target: "coroom_android::guest", "video decoder");
        tracing::info!(target: "quinn::connection", "noise from another crate");
        tracing::warn!(target: "quinn::connection", "warning from another crate");
        tracing::debug!(target: "coroom_android::app", "operation failed");
    });
    let text = fs::read_to_string(&path).expect("log");
    assert!(text.contains("guest: receives 60.0 fps"), "{text}");
    assert!(text.contains("UDP socket buffers"), "{text}");
    assert!(text.contains("video decoder"), "{text}");
    assert!(text.contains("warning from another crate"), "{text}");
    assert!(!text.contains("noise from another crate"), "{text}");
    assert!(!text.contains("operation failed"), "{text}");
    let first = text.lines().next().expect("a line");
    assert!(
        first.as_bytes().get(4) == Some(&b'-') && first.contains('T'),
        "{first}"
    );
}
