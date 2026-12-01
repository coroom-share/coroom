use super::*;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};

pub(super) const X_POLL: Duration = Duration::from_millis(4);

pub(super) const X_PROBE: Duration = Duration::from_secs(1);

#[allow(unsafe_code)]
fn x_state(user: usize) -> Option<(u32, XReading)> {
    let index = u32::try_from(user).ok()?;
    let mut state = XINPUT_STATE::default();
    let code = unsafe { XInputGetState(index, &mut state) };
    if code != ERROR_SUCCESS.0 {
        return None;
    }
    let pad = state.Gamepad;
    Some((
        state.dwPacketNumber,
        XReading {
            buttons: pad.wButtons.0,
            left_trigger: pad.bLeftTrigger,
            right_trigger: pad.bRightTrigger,
            thumbs: [pad.sThumbLX, pad.sThumbLY, pad.sThumbRX, pad.sThumbRY],
        },
    ))
}

pub(super) struct XFlags {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) paused: Arc<AtomicBool>,
    pub(super) shared: XShared,
}

pub(super) fn xinput_loop(link: &Arc<dyn PadLink>, slot: u8, flags: &XFlags) {
    let mut packets: [Option<u32>; X_USERS] = [None; X_USERS];
    let mut probed = [None::<Instant>; X_USERS];
    let mut user = None;
    let mut sent = XReading::default();
    let mut seen_moves = flags.shared.moved.load(Ordering::Acquire);
    let mut was_paused = false;
    while !flags.stop.load(Ordering::Acquire) {
        let now = Instant::now();
        let mut connected = [false; X_USERS];
        let mut moved = [false; X_USERS];
        let mut readings = [XReading::default(); X_USERS];
        for index in 0..X_USERS {
            let due = packets[index].is_some()
                || probed[index].is_none_or(|at| now.saturating_duration_since(at) >= X_PROBE);
            if !due {
                continue;
            }
            probed[index] = Some(now);
            let state = x_state(index);
            moved[index] =
                matches!((packets[index], state), (Some(old), Some((new, _))) if old != new);
            packets[index] = state.map(|(packet, _)| packet);
            if let Some((_, reading)) = state {
                connected[index] = true;
                readings[index] = reading;
            }
        }
        let moves = flags.shared.moved.load(Ordering::Acquire);
        let system_moved = moves != seen_moves;
        seen_moves = moves;
        user = x_user(connected, moved, system_moved, user);
        flags
            .shared
            .reading
            .store(user.is_some(), Ordering::Release);
        let paused = flags.paused.load(Ordering::Acquire);
        if paused != was_paused {
            was_paused = paused;
            if paused {
                for event in pause_events(slot, None) {
                    link.event(event);
                }
                sent = XReading::default();
            }
        }
        if !paused {
            let reading = user.map_or_else(XReading::default, |user| readings[user]);
            for event in x_changes(slot, &sent, &reading) {
                link.event(event);
            }
            sent = reading;
        }
        thread::sleep(X_POLL);
    }
    flags.shared.reading.store(false, Ordering::Release);
}

pub(super) fn spawn_xinput(
    link: &Arc<dyn PadLink>,
    slot: u8,
    paused: &Arc<AtomicBool>,
) -> Option<(Arc<AtomicBool>, JoinHandle<()>, XShared)> {
    let flags = XFlags {
        stop: Arc::new(AtomicBool::new(false)),
        paused: Arc::clone(paused),
        shared: XShared::default(),
    };
    let (stop, shared) = (Arc::clone(&flags.stop), flags.shared.clone());
    let link = Arc::clone(link);
    match thread::Builder::new()
        .name("xinput-gamepad".into())
        .spawn(move || xinput_loop(&link, slot, &flags))
    {
        Ok(thread) => Some((stop, thread, shared)),
        Err(err) => {
            warn!(error = %err, "could not start reading the Xbox gamepad without focus");
            None
        }
    }
}
