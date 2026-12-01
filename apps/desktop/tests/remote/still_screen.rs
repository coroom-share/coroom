use super::*;

pub(crate) struct StillCapturer {
    inner: SyntheticCapturer,
    left: u32,
}

impl Capturer for StillCapturer {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        self.inner.targets()
    }

    fn start(&mut self, target: &CaptureTarget) -> Result<(), CaptureError> {
        self.inner.start(target)
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        self.inner.next_frame()
    }

    fn next_frame_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<Option<CapturedFrame>, CaptureError> {
        if self.left == 0 {
            std::thread::sleep(timeout);
            return Ok(None);
        }
        self.left -= 1;
        self.inner.next_frame().map(Some)
    }

    fn stop(&mut self) {
        self.inner.stop();
    }
}

#[test]
pub(crate) fn k_a_guest_joining_a_still_screen_sees_it() {
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let account = server.config();
    let mut host = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(StillCapturer {
            inner: SyntheticCapturer::new(640, 360, FPS),
            left: 5,
        }),
        EncoderSet::openh264(),
        video(None),
        Arc::new(LatencyLedger::new()),
    );
    host.start().expect("host start");
    let code = room_code(&host);
    let bound = Duration::from_secs(3).mul_f64(common::load_factor());
    for name in ["A", "B"] {
        let mut guest = guest(server.config(), &code, None);
        wait_until(
            &format!("{name}'s connection"),
            Duration::from_secs(15),
            || {
                assert!(!guest.is_finished(), "{:?}", guest.end_reason());
                guest.state() == SessionState::Active
            },
        );
        let connected = Instant::now();
        wait_until(
            &format!("a frame on {name}"),
            bound + Duration::from_secs(20),
            || guest.summary().frames_presented >= 1,
        );
        let took = connected.elapsed();
        println!(
            "{name}: first frame {took:?} after connecting; {:?}",
            guest.video_counters()
        );
        timing_assert!(
            took <= bound,
            "{name} took {took:?} to see the first frame (bound {bound:?})"
        );
        guest.close();
        wait_until("the guest's exit", Duration::from_secs(20), || {
            host.guests().is_empty()
        });
    }
    let counters = host.video_counters();
    println!("host: {counters:?}");
    assert!(
        counters.encoded <= 20,
        "with a still screen almost nothing is encoded: {counters:?}"
    );
    host.close();
    drop(server);
}
