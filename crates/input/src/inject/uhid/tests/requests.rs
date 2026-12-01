use super::*;

#[test]
fn kernel_requests_are_read() {
    let mut output = event(UHID_OUTPUT);
    output[4..7].copy_from_slice(&[0x02, 0xFF, 0x80]);
    put_u16(&mut output, 4 + DATA_MAX, 3);
    output[4 + DATA_MAX + 2] = OUTPUT_REPORT;
    assert_eq!(
        parse_request(&output),
        Some(Request::Output(vec![0x02, 0xFF, 0x80]))
    );
    output[4 + DATA_MAX + 2] = FEATURE_REPORT;
    assert_eq!(parse_request(&output), Some(Request::Other));

    let mut get = event(UHID_GET_REPORT);
    put_u32(&mut get, 4, 9);
    get[8] = 0x05;
    get[9] = FEATURE_REPORT;
    assert_eq!(
        parse_request(&get),
        Some(Request::GetReport {
            id: 9,
            number: 0x05,
            kind: FEATURE_REPORT
        })
    );
    let mut set = event(UHID_SET_REPORT);
    put_u32(&mut set, 4, 11);
    set[8] = 0x01;
    set[9] = OUTPUT_REPORT;
    put_u16(&mut set, 10, 4);
    set[12..16].copy_from_slice(&[0x01, 0x00, 0xFF, 0x40]);
    assert_eq!(
        parse_request(&set),
        Some(Request::SetReport {
            id: 11,
            kind: OUTPUT_REPORT,
            data: vec![0x01, 0x00, 0xFF, 0x40]
        })
    );
    let mut short = set[..14].to_vec();
    put_u16(&mut short, 10, 4000);
    assert_eq!(
        parse_request(&short),
        Some(Request::SetReport {
            id: 11,
            kind: OUTPUT_REPORT,
            data: vec![0x01, 0x00]
        })
    );
    assert_eq!(parse_request(&[1, 0]), None);
    assert_eq!(parse_request(&event(2)), Some(Request::Other));
}

#[test]
fn output_reports_reach_the_queue_by_either_path() {
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixDatagram;
    use std::time::{Duration, Instant};

    let (kernel, ours) = UnixDatagram::pair().expect("socket pair");
    let file = File::from(OwnedFd::from(ours));
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = unbounded();
    let features = BTreeMap::from([(0x05u8, vec![0x05, 1, 2])]);
    let server = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || serve(file, &features, &stop, &tx))
    };
    let deadline = Duration::from_secs(10);
    kernel.set_read_timeout(Some(deadline)).unwrap();
    let mut reply = vec![0u8; EVENT_SIZE];

    let mut output = event(UHID_OUTPUT);
    output[4..7].copy_from_slice(&[0x02, 0xFF, 0x80]);
    put_u16(&mut output, 4 + DATA_MAX, 3);
    output[4 + DATA_MAX + 2] = OUTPUT_REPORT;
    kernel.send(&output).unwrap();
    assert_eq!(rx.recv_timeout(deadline), Ok(vec![0x02, 0xFF, 0x80]));

    let mut set = event(UHID_SET_REPORT);
    put_u32(&mut set, 4, 42);
    set[8] = 0x01;
    set[9] = OUTPUT_REPORT;
    put_u16(&mut set, 10, 4);
    set[12..16].copy_from_slice(&[0x01, 0x00, 0xFF, 0x40]);
    kernel.send(&set).unwrap();
    assert_eq!(rx.recv_timeout(deadline), Ok(vec![0x01, 0x00, 0xFF, 0x40]));
    let read = kernel.recv(&mut reply).expect("reply");
    assert_eq!(get_u32(&reply[..read], 0), UHID_SET_REPORT_REPLY);
    assert_eq!(get_u32(&reply[..read], 4), 42);
    assert_eq!(get_u16(&reply[..read], 8), 0, "no error");

    set[9] = FEATURE_REPORT;
    put_u32(&mut set, 4, 43);
    kernel.send(&set).unwrap();
    let read = kernel.recv(&mut reply).expect("reply");
    assert_eq!(get_u32(&reply[..read], 4), 43);
    assert!(
        rx.try_recv().is_err(),
        "a feature report does not go to the guest"
    );

    let mut get = event(UHID_GET_REPORT);
    put_u32(&mut get, 4, 44);
    get[8] = 0x05;
    get[9] = FEATURE_REPORT;
    kernel.send(&get).unwrap();
    let read = kernel.recv(&mut reply).expect("reply");
    assert_eq!(get_u32(&reply[..read], 0), UHID_GET_REPORT_REPLY);
    assert_eq!(&reply[12..15], &[0x05, 1, 2]);

    stop.store(true, Ordering::Release);
    let started = Instant::now();
    server.join().expect("uhid thread");
    assert!(started.elapsed() < deadline);
}
