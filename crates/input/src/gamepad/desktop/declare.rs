use super::*;

pub(super) fn declare(
    link: &Arc<dyn PadLink>,
    slot: u8,
    key: &PadKey,
    paused: &Arc<AtomicBool>,
    direct: bool,
) -> RawPad {
    let device = |transport| PadData::Device {
        slot,
        device: GamepadDevice {
            name: key.name.clone(),
            vendor: key.vendor,
            product: key.product,
            version: 0,
            bus: 3,
            transport,
        },
    };
    let idle = |hid, declared: Option<PadData>| RawPad {
        stop: Arc::new(AtomicBool::new(false)),
        thread: None,
        outputs: None,
        hid,
        declared: Arc::new(Mutex::new(declared)),
        dead: Arc::new(AtomicBool::new(false)),
        xinput: None,
    };
    #[cfg(any(
        all(target_os = "linux", feature = "linux-portal"),
        target_os = "windows"
    ))]
    {
        let Some(info) = platform::find(key.vendor, key.product) else {
            let transport = if platform::is_xinput(key.vendor, key.product) {
                GamepadTransport::XInput
            } else {
                GamepadTransport::Converted {
                    reason: PadNote::NoRawInterface.wire().into(),
                }
            };
            info!(
                slot,
                name = %key.name,
                vendor = format_args!("{:04x}", key.vendor),
                product = format_args!("{:04x}", key.product),
                transport = ?transport,
                "gamepad in the slot"
            );
            let polled = matches!(transport, GamepadTransport::XInput);
            let declared = device(transport);
            link.pad(declared.clone());
            #[cfg(target_os = "windows")]
            if polled && let Some((stop, thread, shared)) = spawn_xinput(link, slot, paused) {
                return RawPad {
                    stop,
                    thread: Some(thread),
                    outputs: None,
                    hid: false,
                    declared: Arc::new(Mutex::new(Some(declared))),
                    dead: Arc::new(AtomicBool::new(false)),
                    xinput: Some(shared),
                };
            }
            let _ = polled;
            return idle(false, Some(declared));
        };
        let opened = platform::open(&info).and_then(|reader| {
            let writer = reader.try_clone()?;
            Ok((reader, writer))
        });
        let (reader, writer) = match opened {
            Ok(pair) => pair,
            Err(err) => {
                warn!(error = %err, "{}", platform::HELP);
                let declared = device(GamepadTransport::Converted {
                    reason: platform::NO_ACCESS.wire().into(),
                });
                link.pad(declared.clone());
                return idle(false, Some(declared));
            }
        };
        let outputs = PadOutputs::new(
            Box::new(writer),
            info.summary.clone(),
            &info.name,
            platform::WRITE_HELP,
        );
        let stop = Arc::new(AtomicBool::new(false));
        let declared = Arc::new(Mutex::new(None));
        let dead = Arc::new(AtomicBool::new(false));
        let thread = {
            let (link, dead) = (Arc::clone(link), Arc::clone(&dead));
            let flags = RawFlags {
                stop: Arc::clone(&stop),
                paused: Arc::clone(paused),
                declared: Arc::clone(&declared),
            };
            thread::Builder::new()
                .name("raw-gamepad".into())
                .spawn(move || {
                    raw_loop(reader, info, slot, &link, &flags, direct);
                    if !flags.stop.load(Ordering::Acquire) {
                        dead.store(true, Ordering::Release);
                    }
                })
        };
        let thread = match thread {
            Ok(thread) => Some(thread),
            Err(err) => {
                warn!(error = %err, "could not start reading the gamepad raw");
                return declare_converted(link, slot, key, PadNote::RawBroke);
            }
        };
        RawPad {
            stop,
            declared,
            dead,
            thread,
            outputs: Some(outputs),
            hid: true,
            xinput: None,
        }
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "linux-portal"),
        target_os = "windows"
    )))]
    {
        let _ = (paused, direct);
        let declared = device(GamepadTransport::Converted {
            reason: PadNote::NotThisSystem.wire().into(),
        });
        link.pad(declared.clone());
        idle(false, Some(declared))
    }
}

pub(super) fn kind_of(key: &PadKey) -> PadKind {
    #[cfg(any(
        all(target_os = "linux", feature = "linux-portal"),
        target_os = "windows"
    ))]
    {
        match platform::find(key.vendor, key.product) {
            Some(info) if platform::open(&info).is_ok() => PadKind::Hid,
            Some(_) => PadKind::Converted(platform::NO_ACCESS),
            None if platform::is_xinput(key.vendor, key.product) => PadKind::XInput,
            None => PadKind::Converted(PadNote::NoRawInterface),
        }
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "linux-portal"),
        target_os = "windows"
    )))]
    {
        let _ = key;
        PadKind::Converted(PadNote::NotThisSystem)
    }
}
