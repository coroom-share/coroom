use super::*;
use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
use std::io::IoSlice;
use std::os::unix::net::UnixStream;

#[test]
fn requests_are_read_strictly() {
    assert_eq!(parse_request("attach 65537 2\n"), Ok((65537, 2)));
    for bad in [
        "",
        "attach",
        "attach 1",
        "attach 0 2",
        "attach 1 5",
        "attach 1 2 3",
        "detach 1 2",
        "attach -1 2",
        "attach 1 two",
    ] {
        assert!(parse_request(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn only_free_usb2_ports_are_used() {
    let status = "hub port sta spd dev      sockfd local_busid\n\
                  hs  0000 006 002 00010002 000005 1-1\n\
                  hs  0001 004 000 00000000 000000 0-0\n\
                  hs  0002 004 000 00000000 000000 0-0\n\
                  ss  0008 004 000 00000000 000000 0-0\n";
    assert_eq!(free_ports(status), vec![1, 2]);
    assert!(free_ports("hub port sta\n").is_empty());
}

#[test]
fn a_request_with_a_socket_is_written_to_attach() {
    let vhci = std::env::temp_dir().join(format!("coroom-vhci-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&vhci);
    std::fs::create_dir_all(&vhci).unwrap();
    std::fs::write(
        vhci.join("status"),
        "hub port sta spd dev      sockfd local_busid\n\
         hs  0000 006 002 00010002 000005 1-1\n\
         hs  0001 004 000 00000000 000000 0-0\n",
    )
    .unwrap();
    std::fs::write(vhci.join("attach"), "").unwrap();

    let (client, server) = UnixStream::pair().unwrap();
    let (usbip, _kernel) = UnixStream::pair().unwrap();
    let fds = [usbip.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    assert!(control.push(SendAncillaryMessage::ScmRights(&fds)));
    sendmsg(
        &client,
        &[IoSlice::new(b"attach 65537 2\n")],
        &mut control,
        SendFlags::empty(),
    )
    .unwrap();
    assert_eq!(handle(server.as_fd(), &vhci), Ok(1));
    let written = std::fs::read_to_string(vhci.join("attach")).unwrap();
    let fields: Vec<&str> = written.split(' ').collect();
    assert_eq!(fields[0], "1");
    assert!(
        fields[1].parse::<i32>().unwrap() > 2,
        "a received descriptor: {written}"
    );
    assert_eq!(&fields[2..], ["65537", "2"]);

    std::fs::write(vhci.join("attach"), "").unwrap();
    let (client, server) = UnixStream::pair().unwrap();
    (&client).write_all(b"attach 65537 2\n").unwrap();
    assert!(handle(server.as_fd(), &vhci).is_err());
    assert_eq!(std::fs::read_to_string(vhci.join("attach")).unwrap(), "");
    let _ = std::fs::remove_dir_all(&vhci);
}
