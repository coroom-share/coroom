use super::*;

#[test]
pub(crate) fn t_a_guest_turning_the_video_back_on_reports_no_loss() {
    let _serial = serial();
    let server = TestServer::start();
    let account = server.config();
    let mut host = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(640, 360, FPS)),
        EncoderSet::openh264(),
        video(None),
        Arc::new(LatencyLedger::new()),
    );
    host.start().expect("host start");
    let code = room_code(&host);
    let mut watcher = guest(server.config(), &code, None);
    let resumer_account = server.config();
    let resumer_user = resumer_account.user;
    let mut resumer = guest(resumer_account, &code, None);
    wait_until("the video on both", Duration::from_secs(20), || {
        watcher.summary().frames_presented >= u64::from(FPS)
            && resumer.summary().frames_presented >= u64::from(FPS)
    });
    let before = encoder_kbps(&watcher);

    resumer.set_video_paused(true).expect("turn the video off");
    wait_until("the host sees it off", Duration::from_secs(10), || {
        host_sees_paused(&host, resumer_user, true)
    });
    wait_steady("what arrives with the video off", || {
        resumer.video_counters().received
    });
    let link = resumer.link().expect("link");
    let watched = watcher.video_counters().received;
    wait_until(
        "two seconds of the other's video",
        Duration::from_secs(20),
        || watcher.video_counters().received >= watched + 2 * u64::from(FPS),
    );

    let presented = resumer.summary().frames_presented;
    let errors = resumer.summary().decode_errors;
    resumer.set_video_paused(false).expect("turn the video on");
    wait_until(
        "the image when turning it on",
        Duration::from_secs(20),
        || resumer.summary().frames_presented > presented,
    );
    let resumed = resumer.video_counters().received;
    let mut targets = Vec::new();
    wait_until(
        "one second of video after turning it on",
        Duration::from_secs(20),
        || {
            targets.push(encoder_kbps(&watcher));
            resumer.video_counters().received >= resumed + u64::from(FPS)
        },
    );
    let after = resumer.link().expect("link");
    let dropped = after.groups_dropped - link.groups_dropped;
    println!(
        "after turning on: {dropped} groups lost, loss {:.2} % → {:.2} %; target {before} → {targets:?} kbit/s",
        link.loss_percent, after.loss_percent
    );
    assert!(
        dropped < u64::from(FPS) / 2,
        "the group skip counted as loss: {dropped} groups"
    );
    assert_eq!(
        resumer.summary().decode_errors,
        errors,
        "it got something it could not decode"
    );
    let lowest = targets.iter().copied().min().unwrap_or(0);
    timing_assert!(
        lowest * 2 >= before,
        "the encoder target fell from {before} to {lowest} kbit/s when the video was turned on"
    );
    resumer.close();
    watcher.close();
    host.close();
    drop(server);
}
