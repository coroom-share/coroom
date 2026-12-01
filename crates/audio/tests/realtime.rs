use coroom_audio::realtime::promote_current_thread;

#[test]
fn promotion_never_panics_and_explains_a_refusal() {
    let handle = std::thread::spawn(promote_current_thread);
    match handle.join().expect("the thread does not panic") {
        Ok(via) => assert!(!via.is_empty()),
        Err(reason) => assert!(!reason.is_empty()),
    }
}
