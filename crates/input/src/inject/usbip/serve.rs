use super::*;

pub(super) fn serve(
    mut stream: UnixStream,
    model: &UsbModel,
    shared: &Mutex<Shared>,
    tx: &Sender<Vec<u8>>,
    slot: u8,
) {
    loop {
        let command = match read_command(&mut stream) {
            Ok(Some(command)) => command,
            Ok(None) => return,
            Err(err) => {
                debug!(error = %err, "virtual USB: the kernel closed the connection");
                return;
            }
        };
        let mut shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let message = match command {
            Command::Unlink { seqnum, target } => {
                let before = shared.pending.len();
                shared.pending.retain(|(pending, _)| *pending != target);
                let status = if shared.pending.len() < before {
                    ECONNRESET
                } else {
                    0
                };
                Some(ret_unlink(seqnum, status))
            }
            Command::Submit(submit) if submit.packets != 0 && submit.packets != u32::MAX => {
                Some(ret_submit(submit.seqnum, EPIPE, &[], 0))
            }
            Command::Submit(submit) if submit.ep == 0 => {
                let (reply, output) =
                    model.control(submit.setup, &submit.data, shared.last_input.as_deref());
                crate::hid_trace!(
                    slot,
                    setup = %crate::hidtrace::hex(&submit.setup),
                    data = %crate::hidtrace::hex(&submit.data),
                    reply = ?reply,
                    "virtual USB: control request"
                );
                if let Some(output) = output {
                    let _ = tx.send(output);
                }
                Some(match reply {
                    Reply::Data(data) if submit.input => {
                        let len = data.len().min(submit.length as usize);
                        ret_submit(submit.seqnum, 0, &data[..len], len as u32)
                    }
                    Reply::Data(_) | Reply::Stall => ret_submit(submit.seqnum, EPIPE, &[], 0),
                    Reply::Ack => ret_submit(submit.seqnum, 0, &[], submit.data.len() as u32),
                })
            }
            Command::Submit(submit) if submit.ep == 1 && submit.input => {
                match shared.queued.pop_front() {
                    Some(data) => {
                        let len = data.len().min(submit.length as usize);
                        Some(ret_submit(submit.seqnum, 0, &data[..len], len as u32))
                    }
                    None => {
                        shared.pending.push_back((submit.seqnum, submit.length));
                        None
                    }
                }
            }
            Command::Submit(submit) if submit.ep == 1 => {
                let output = model.interrupt_out(&submit.data);
                crate::hid_trace!(slot, data = %crate::hidtrace::hex(&output), "virtual USB: interrupt output");
                let _ = tx.send(output);
                Some(ret_submit(submit.seqnum, 0, &[], submit.data.len() as u32))
            }
            Command::Submit(submit) => Some(ret_submit(submit.seqnum, EPIPE, &[], 0)),
        };
        if let Some(message) = message
            && let Err(err) = shared.send(&message)
        {
            warn!(error = %err, "virtual USB: the kernel stopped serving the gamepad");
            return;
        }
    }
}
