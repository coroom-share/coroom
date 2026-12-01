use super::*;

pub fn free_ports(status: &str) -> Vec<u32> {
    status
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let hub = fields.next()?;
            let port: u32 = fields.next()?.parse().ok()?;
            let state: u32 = fields.next()?.parse().ok()?;
            (hub == "hs" && state == 4).then_some(port)
        })
        .collect()
}

pub(super) fn attach_direct(
    vhci: &Path,
    kernel: &UnixStream,
    devid: u32,
    speed: u32,
) -> std::io::Result<u32> {
    let mut names: Vec<_> = std::fs::read_dir(vhci)?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("status"))
        .map(|entry| entry.path())
        .collect();
    names.sort();
    let mut status = String::new();
    for name in names {
        status.push_str(&std::fs::read_to_string(name)?);
    }
    let mut last = std::io::Error::other("vhci-hcd has no free ports");
    for port in free_ports(&status).into_iter().take(ATTACH_TRIES) {
        let request = format!("{port} {} {devid} {speed}", kernel.as_raw_fd());
        let written = std::fs::OpenOptions::new()
            .write(true)
            .open(vhci.join("attach"))
            .and_then(|mut file| file.write_all(request.as_bytes()));
        match written {
            Ok(()) => return Ok(port),
            Err(err) if err.raw_os_error() == Some(EBUSY) => last = err,
            Err(err) => return Err(err),
        }
    }
    Err(last)
}

pub(super) fn helper_socket() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join(HELPER_SOCKET))
}

pub(super) fn attach_by_helper(
    socket: &Path,
    kernel: &UnixStream,
    devid: u32,
    speed: u32,
) -> Result<u32, InputError> {
    use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
    use std::io::{BufRead, BufReader, IoSlice};
    use std::mem::MaybeUninit;
    use std::os::fd::AsFd;

    let helper_error = |what: String| InputError::Backend(format!("virtual USB (helper): {what}"));
    let stream = UnixStream::connect(socket).map_err(|err| helper_error(err.to_string()))?;
    stream
        .set_read_timeout(Some(HELPER_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(HELPER_TIMEOUT)))
        .map_err(|err| helper_error(err.to_string()))?;
    let request = format!("attach {devid} {speed}\n");
    let fds = [kernel.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    control.push(SendAncillaryMessage::ScmRights(&fds));
    sendmsg(
        &stream,
        &[IoSlice::new(request.as_bytes())],
        &mut control,
        SendFlags::empty(),
    )
    .map_err(|err| helper_error(err.to_string()))?;
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(|err| helper_error(err.to_string()))?;
    parse_helper_reply(&reply).map_err(helper_error)
}

pub(super) fn parse_helper_reply(reply: &str) -> Result<u32, String> {
    let reply = reply.trim();
    if let Some(port) = reply.strip_prefix("ok ") {
        port.trim()
            .parse()
            .map_err(|_| format!("invalid reply: {reply}"))
    } else if let Some(reason) = reply.strip_prefix("error ") {
        Err(reason.to_owned())
    } else if reply.is_empty() {
        Err("did not answer".to_owned())
    } else {
        Err(format!("invalid reply: {reply}"))
    }
}

pub(super) fn vhci_error(err: &std::io::Error) -> InputError {
    match err.kind() {
        ErrorKind::NotFound | ErrorKind::PermissionDenied => {
            InputError::Uinput(VHCI_HELP.to_owned())
        }
        ErrorKind::ReadOnlyFilesystem => InputError::Uinput(READ_ONLY_HELP.to_owned()),
        _ => InputError::Backend(format!("virtual USB: {err}")),
    }
}
