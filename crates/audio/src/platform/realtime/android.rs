const THREAD_PRIORITY_AUDIO: i32 = -16;

pub(crate) fn promote(_priority: u32) -> Result<&'static str, String> {
    let tid = rustix::thread::gettid();
    rustix::process::setpriority_process(Some(tid), THREAD_PRIORITY_AUDIO)
        .map(|()| "nice -16 (THREAD_PRIORITY_AUDIO)")
        .map_err(|err| format!("setpriority: {err}"))
}
