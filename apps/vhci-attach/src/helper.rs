use std::io::{IoSliceMut, Write};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use rustix::net::sockopt::{self, Timeout};
use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SocketType, recvmsg};

#[cfg(test)]
mod tests;

const VHCI: &str = "/sys/devices/platform/vhci_hcd.0";

const SPEEDS: [u32; 3] = [1, 2, 3];

const TRIES: usize = 3;

const TIMEOUT: Duration = Duration::from_secs(5);

pub fn main() -> ExitCode {
    let stdin = std::io::stdin();
    let conn = stdin.as_fd();
    let _ = sockopt::set_socket_timeout(conn, Timeout::Recv, Some(TIMEOUT));
    let _ = sockopt::set_socket_timeout(conn, Timeout::Send, Some(TIMEOUT));
    let reply = handle(conn, Path::new(VHCI));
    let ok = reply.is_ok();
    let line = match reply {
        Ok(port) => format!("ok {port}\n"),
        Err(reason) => {
            eprintln!("coroom-vhci-attach: {reason}");
            format!("error {reason}\n")
        }
    };
    let _ = rustix::net::send(conn, line.as_bytes(), rustix::net::SendFlags::empty());
    let _ = std::io::stderr().flush();
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

pub fn handle(conn: BorrowedFd<'_>, vhci: &Path) -> Result<u32, String> {
    let mut buffer = [0u8; 256];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(4))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let received = recvmsg(
        conn,
        &mut [IoSliceMut::new(&mut buffer)],
        &mut control,
        RecvFlags::CMSG_CLOEXEC,
    )
    .map_err(|err| format!("could not read the request: {err}"))?;
    let mut fds: Vec<OwnedFd> = Vec::new();
    for message in control.drain() {
        if let RecvAncillaryMessage::ScmRights(rights) = message {
            fds.extend(rights);
        }
    }
    let text = String::from_utf8_lossy(&buffer[..received.bytes.min(buffer.len())]);
    let (devid, speed) = parse_request(&text)?;
    let [socket] = fds.as_slice() else {
        return Err("expected one attached socket".to_owned());
    };
    if sockopt::socket_type(socket) != Ok(SocketType::STREAM) {
        return Err("the attachment is not a stream socket".to_owned());
    }
    attach(vhci, socket.as_raw_fd(), devid, speed)
}

pub fn parse_request(text: &str) -> Result<(u32, u32), String> {
    let invalid = || "invalid request".to_owned();
    let mut parts = text.split_whitespace();
    if parts.next() != Some("attach") {
        return Err(invalid());
    }
    let devid: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(invalid)?;
    let speed: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(invalid)?;
    if parts.next().is_some() || devid == 0 || !SPEEDS.contains(&speed) {
        return Err(invalid());
    }
    Ok((devid, speed))
}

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

fn attach(vhci: &Path, fd: i32, devid: u32, speed: u32) -> Result<u32, String> {
    let mut names: Vec<_> = std::fs::read_dir(vhci)
        .map_err(|err| format!("vhci-hcd is not loaded: {err}"))?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("status"))
        .map(|entry| entry.path())
        .collect();
    names.sort();
    let mut status = String::new();
    for name in names {
        status.push_str(&std::fs::read_to_string(&name).map_err(|err| err.to_string())?);
    }
    let mut last = "vhci-hcd has no free ports".to_owned();
    for port in free_ports(&status).into_iter().take(TRIES) {
        let written = std::fs::OpenOptions::new()
            .write(true)
            .open(vhci.join("attach"))
            .and_then(|mut file| file.write_all(format!("{port} {fd} {devid} {speed}").as_bytes()));
        match written {
            Ok(()) => return Ok(port),
            Err(err) => last = format!("could not write to attach: {err}"),
        }
    }
    Err(last)
}
