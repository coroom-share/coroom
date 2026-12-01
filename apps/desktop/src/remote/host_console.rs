use super::*;

pub fn auto_allow_guest(
    session: &mut RemoteSession,
    guest: GuestId,
    auto: AutoAllow,
) -> Result<String, String> {
    let guests = session.guests();
    let mut permissions = guests
        .iter()
        .find(|status| status.guest == guest)
        .map(|status| status.permissions)
        .ok_or_else(|| format!("guest {} is no longer here", guest.0))?;
    permissions.keyboard_mouse |= auto.keyboard_mouse;
    if auto.gamepad && permissions.gamepad_slot.is_none() {
        permissions.gamepad_slot = free_slot(&guests);
        if permissions.gamepad_slot.is_none() {
            eprintln!("Warning: no free gamepad slots left for guest {}.", guest.0);
        }
    }
    session
        .set_permissions(guest, permissions)
        .map(|()| {
            format!(
                "Guest {} with automatic permission: {}.",
                guest.0,
                permissions_label(&permissions)
            )
        })
        .map_err(|err| err.to_string())
}

pub fn stdin_lines() -> Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut line = String::new();
        loop {
            line.clear();
            match std::io::BufRead::read_line(&mut stdin.lock(), &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if tx.send(line.trim().to_owned()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    rx
}

pub fn run_host_console(
    session: &mut RemoteSession,
    lines: &Receiver<String>,
    joined: &Receiver<GuestId>,
    auto: AutoAllow,
    invites: &[String],
    resolve: FriendResolver<'_>,
) {
    let mut pending: Vec<String> = invites.to_vec();
    loop {
        if session.wait(Duration::from_millis(50)) {
            return;
        }
        if !pending.is_empty() && session.room_code().is_some() {
            for name in pending.drain(..) {
                match invite_friend(session, resolve, &name) {
                    Ok(message) => eprintln!("{message}"),
                    Err(err) => eprintln!("Warning: could not invite {name}: {err}"),
                }
            }
        }
        for guest in joined.try_iter() {
            if auto.is_empty() {
                continue;
            }
            match auto_allow_guest(session, guest, auto) {
                Ok(message) => eprintln!("{message}"),
                Err(err) => eprintln!("Warning: {err}"),
            }
        }
        loop {
            match lines.try_recv() {
                Ok(line) => match parse_console(&line) {
                    Ok(None) => {}
                    Ok(Some(ConsoleCommand::Quit)) => {
                        eprintln!("Closing the room.");
                        return;
                    }
                    Ok(Some(command)) => match apply_console(session, command, resolve) {
                        Ok(message) if message.is_empty() => {}
                        Ok(message) => eprintln!("{message}"),
                        Err(err) => eprintln!("error: {err}"),
                    },
                    Err(err) => eprintln!("error: {err}"),
                },
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
    }
}
