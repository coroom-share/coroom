use super::*;

#[test]
fn the_kernel_side_of_the_socket_is_answered() {
    fn submit(seqnum: u32, input: bool, ep: u32, length: u32, setup: [u8; 8]) -> Vec<u8> {
        let mut out = vec![0u8; HEADER];
        put_be32(&mut out, 0, CMD_SUBMIT);
        put_be32(&mut out, 4, seqnum);
        put_be32(&mut out, 8, 0x0001_0002);
        put_be32(&mut out, 12, u32::from(input));
        put_be32(&mut out, 16, ep);
        put_be32(&mut out, 24, length);
        out[40..48].copy_from_slice(&setup);
        out
    }
    fn read_ret(stream: &mut UnixStream, input: bool) -> (u32, u32, i32, Vec<u8>) {
        let mut header = [0u8; HEADER];
        stream.read_exact(&mut header).unwrap();
        let command = be32(&header, 0);
        let len = if command == RET_SUBMIT && input {
            be32(&header, 24) as usize
        } else {
            0
        };
        let mut data = vec![0u8; len];
        stream.read_exact(&mut data).unwrap();
        (command, be32(&header, 4), be32(&header, 20) as i32, data)
    }

    let (ours, mut kernel) = UnixStream::pair().unwrap();
    kernel
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
    let model = UsbModel::new(&wheel()).unwrap();
    let shared = Arc::new(Mutex::new(Shared {
        writer: ours.try_clone().unwrap(),
        pending: VecDeque::new(),
        queued: VecDeque::new(),
        last_input: None,
    }));
    let (tx, outputs) = unbounded();
    let server = {
        let (shared, model) = (Arc::clone(&shared), model.clone());
        let stream = ours.try_clone().unwrap();
        thread::spawn(move || serve(stream, &model, &shared, &tx, 1))
    };
    let mut pad = UsbPad {
        shared,
        stream: ours,
        reader: Some(server),
        outputs,
        port: 0,
        slot: 1,
        reports: 0,
    };

    kernel
        .write_all(&submit(1, true, 0, 18, setup(0x80, 6, 0x0100, 18)))
        .unwrap();
    let (command, seqnum, status, device) = read_ret(&mut kernel, true);
    assert_eq!((command, seqnum, status), (RET_SUBMIT, 1, 0));
    assert_eq!(&device[8..12], &[0x6d, 0x04, 0x94, 0xc2]);

    kernel.write_all(&submit(2, true, 1, 64, [0; 8])).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while pad.shared.lock().unwrap().pending.is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "the request did not arrive"
        );
        thread::yield_now();
    }
    pad.input(&[0x34, 0x12, 0x01]).unwrap();
    assert_eq!(
        read_ret(&mut kernel, true),
        (RET_SUBMIT, 2, 0, vec![0x34, 0x12, 0x01])
    );

    pad.input(&[0x00, 0x80, 0x02]).unwrap();
    kernel.write_all(&submit(3, true, 1, 64, [0; 8])).unwrap();
    assert_eq!(
        read_ret(&mut kernel, true),
        (RET_SUBMIT, 3, 0, vec![0x00, 0x80, 0x02])
    );

    kernel.write_all(&submit(4, true, 1, 64, [0; 8])).unwrap();
    let mut unlink = vec![0u8; HEADER];
    put_be32(&mut unlink, 0, CMD_UNLINK);
    put_be32(&mut unlink, 4, 5);
    put_be32(&mut unlink, 20, 4);
    kernel.write_all(&unlink).unwrap();
    let (command, seqnum, status, _) = read_ret(&mut kernel, true);
    assert_eq!((command, seqnum, status), (RET_UNLINK, 5, ECONNRESET));

    let mut out = submit(6, false, 1, 7, [0; 8]);
    out.extend_from_slice(&[0xf8, 0x0a, 0, 0, 0, 0, 0]);
    kernel.write_all(&out).unwrap();
    assert_eq!(read_ret(&mut kernel, false), (RET_SUBMIT, 6, 0, vec![]));
    assert_eq!(pad.take_outputs(), vec![vec![0, 0xf8, 0x0a, 0, 0, 0, 0, 0]]);

    drop(kernel);
    drop(pad);
}
