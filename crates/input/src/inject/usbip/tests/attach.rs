use super::*;

#[test]
#[ignore = "needs vhci-hcd, permission on its attach, hid-logitech and COROOM_VHCI_ATTACH_BIN"]
fn a_wheel_is_attached_through_the_host_helper() {
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixListener;
    let helper = std::env::var_os("COROOM_VHCI_ATTACH_BIN").expect("COROOM_VHCI_ATTACH_BIN");
    let dir = std::env::temp_dir().join(format!("coroom-vhci-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("attach.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = thread::spawn(move || {
        let (conn, _) = listener.accept().unwrap();
        std::process::Command::new(helper)
            .stdin(std::process::Stdio::from(OwnedFd::from(conn)))
            .status()
            .unwrap()
    });
    let mut pad =
        UsbPad::attach_at(Path::new(VHCI_PATH), Some(&socket), 205, &wheel()).expect("virtual USB");
    assert!(server.join().unwrap().success());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut outputs = Vec::new();
    while std::time::Instant::now() < deadline
        && !outputs
            .iter()
            .any(|out: &Vec<u8>| out.get(1) == Some(&0xf8))
    {
        pad.input(&[0x00, 0x80, 0x00]).ok();
        outputs.extend(pad.take_outputs());
        thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        outputs.iter().any(|out| out.get(1) == Some(&0xf8)),
        "hid-logitech should send the mode switch: {outputs:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[ignore = "needs setup-vhci.sh run on the host and hid-logitech in the kernel"]
fn a_wheel_is_attached_through_the_installed_socket() {
    let socket = helper_socket().expect("XDG_RUNTIME_DIR");
    let mut pad =
        UsbPad::attach_at(Path::new(VHCI_PATH), Some(&socket), 206, &wheel()).expect("virtual USB");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut outputs = Vec::new();
    while std::time::Instant::now() < deadline
        && !outputs
            .iter()
            .any(|out: &Vec<u8>| out.get(1) == Some(&0xf8))
    {
        pad.input(&[0x00, 0x80, 0x00]).ok();
        outputs.extend(pad.take_outputs());
        thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        outputs.iter().any(|out| out.get(1) == Some(&0xf8)),
        "hid-logitech should send the mode switch: {outputs:?}"
    );
}

#[test]
#[ignore = "needs vhci-hcd loaded, permission on its attach and hid-logitech in the kernel"]
fn a_native_wheel_on_the_virtual_usb_gets_force_feedback() {
    let mut native = wheel();
    native.product = 0xc24f;
    native.version = 0x8900;
    let mut pad = UsbPad::attach(204, &native).expect("virtual USB");
    let range = [0, 0xf8, 0x81, 0x84, 0x03, 0, 0, 0];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut outputs = Vec::new();
    while std::time::Instant::now() < deadline && !outputs.contains(&range.to_vec()) {
        pad.input(&[0x00, 0x80, 0x00]).ok();
        outputs.extend(pad.take_outputs());
        thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        outputs.contains(&range.to_vec()),
        "lg4ff should set the 900 degree range: {outputs:?}"
    );
}

#[test]
#[ignore = "needs vhci-hcd loaded, permission on its attach and hid-logitech in the kernel"]
fn a_wheel_on_the_virtual_usb_gets_its_real_driver() {
    let mut pad = UsbPad::attach(203, &wheel()).expect("virtual USB");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut outputs = Vec::new();
    while std::time::Instant::now() < deadline
        && !outputs
            .iter()
            .any(|out: &Vec<u8>| out.get(1) == Some(&0xf8))
    {
        pad.input(&[0x00, 0x80, 0x00]).ok();
        outputs.extend(pad.take_outputs());
        thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        outputs.iter().any(|out| out.get(1) == Some(&0xf8)),
        "hid-logitech should send the mode switch: {outputs:?}"
    );
}
