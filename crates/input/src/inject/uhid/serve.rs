use super::*;

pub(super) fn serve(
    mut file: File,
    features: &BTreeMap<u8, Vec<u8>>,
    stop: &AtomicBool,
    tx: &Sender<Vec<u8>>,
) {
    let mut buffer = vec![0u8; EVENT_SIZE];
    while !stop.load(Ordering::Acquire) {
        let mut fds = [rustix::event::PollFd::new(
            &file,
            rustix::event::PollFlags::IN,
        )];
        let timeout = rustix::time::Timespec {
            tv_sec: 0,
            tv_nsec: 100_000_000,
        };
        match rustix::event::poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(rustix::io::Errno::INTR) => continue,
            Ok(_) => {}
            Err(err) => {
                warn!(error = %err, "{GONE}");
                return;
            }
        }
        let read = match file.read(&mut buffer) {
            Ok(read) => read,
            Err(err) if err.kind() == ErrorKind::WouldBlock => continue,
            Err(err) => {
                warn!(error = %err, "{GONE}");
                return;
            }
        };
        trace_kernel_event(&buffer[..read]);
        let reply = match parse_request(&buffer[..read]) {
            Some(Request::Output(data)) => {
                let _ = tx.send(data);
                None
            }
            Some(Request::GetReport { id, number, kind }) => Some(get_report_reply(
                id,
                match features.get(&number) {
                    Some(data) if kind == FEATURE_REPORT => Ok(data.as_slice()),
                    _ => Err(EIO),
                },
            )),
            Some(Request::SetReport { id, kind, data }) => {
                if kind == OUTPUT_REPORT && !data.is_empty() {
                    let _ = tx.send(data);
                }
                Some(set_report_reply(id, 0))
            }
            Some(Request::Other) | None => None,
        };
        if let Some(reply) = &reply {
            let kind = get_u32(reply, 0);
            crate::hid_trace!(
                reply = if kind == UHID_GET_REPORT_REPLY { "GET_REPORT_REPLY" } else { "SET_REPORT_REPLY" },
                id = get_u32(reply, 4),
                err = get_u16(reply, 8),
                data = %if kind == UHID_GET_REPORT_REPLY {
                    crate::hidtrace::hex(&reply[12..12 + usize::from(get_u16(reply, 10)).min(DATA_MAX)])
                } else {
                    String::new()
                },
                "uhid → kernel"
            );
        }
        if let Some(reply) = reply
            && let Err(err) = write_event(&mut file, &reply)
        {
            debug!(error = %err, "UHID: reply");
        }
    }
}
