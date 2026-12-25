use super::*;

pub(crate) fn free_slot(guests: &[GuestStatus]) -> Option<u8> {
    (1..=coroom_session::input::max_gamepads()).find(|slot| {
        guests
            .iter()
            .all(|g| g.permissions.gamepad_slot != Some(*slot))
    })
}

pub(crate) fn permissions_of(session: &RemoteSession, guest: u32) -> Result<Permissions, String> {
    session
        .guests()
        .iter()
        .find(|status| status.guest.0 == guest)
        .map(|status| status.permissions)
        .ok_or_else(|| format!("there is no guest {guest} in the room (see `list`)"))
}

pub type FriendResolver<'a> = &'a dyn Fn(&str) -> Result<u64, String>;

pub fn invite_friend(
    session: &RemoteSession,
    resolve: FriendResolver<'_>,
    name: &str,
) -> Result<String, String> {
    let user = resolve(name)?;
    session.invite(user).map_err(|err| err.to_string())?;
    Ok(format!(
        "Invitation sent to {name} (if they are not online, you will see a warning)."
    ))
}

pub fn apply_console(
    session: &mut RemoteSession,
    command: ConsoleCommand,
    resolve: FriendResolver<'_>,
) -> Result<String, String> {
    let set = |session: &mut RemoteSession, guest: u32, permissions: Permissions| {
        session
            .set_permissions(GuestId(guest), permissions)
            .map(|()| format!("Guest {guest}: {}.", permissions_label(&permissions)))
            .map_err(|err| err.to_string())
    };
    match command {
        ConsoleCommand::Help => Ok(CONSOLE_HELP.to_owned()),
        ConsoleCommand::List => {
            let guests = session.guests();
            if guests.is_empty() {
                Ok(format!(
                    "No guests. Room code: {}",
                    session
                        .room_code()
                        .unwrap_or_else(|| "(being created)".into())
                ))
            } else {
                Ok(guests.iter().map(describe_guest).collect::<Vec<_>>().join(
                    "
",
                ))
            }
        }
        ConsoleCommand::Allow(guest, grant) => {
            let mut permissions = permissions_of(session, guest)?;
            match grant {
                Grant::KeyboardMouse => permissions.keyboard_mouse = true,
                Grant::Pad(slot) => permissions.gamepad_slot = Some(slot),
                Grant::Raw => permissions.gamepad_raw = true,
                Grant::Voice => permissions.voice = true,
            }
            set(session, guest, permissions)
        }
        ConsoleCommand::Deny(guest, revoke) => {
            let mut permissions = permissions_of(session, guest)?;
            match revoke {
                Revoke::KeyboardMouse => permissions.keyboard_mouse = false,
                Revoke::Pad => permissions.gamepad_slot = None,
                Revoke::Raw => permissions.gamepad_raw = false,
                Revoke::Voice => permissions.voice = false,
            }
            set(session, guest, permissions)
        }
        ConsoleCommand::Pause => session
            .set_paused(true)
            .map(|()| "Input paused: everything pressed was released.".to_owned())
            .map_err(|err| format!("could not pause: {err}")),
        ConsoleCommand::Resume => session
            .set_paused(false)
            .map(|()| "Input resumed.".to_owned())
            .map_err(|err| format!("could not resume: {err}")),
        ConsoleCommand::Kick(guest) => session
            .kick(GuestId(guest))
            .map(|()| format!("Kicking guest {guest}…"))
            .map_err(|err| err.to_string()),
        ConsoleCommand::Invite(name) => invite_friend(session, resolve, &name),
        ConsoleCommand::Say(text) => session
            .send_chat(&text)
            .map(|()| String::new())
            .map_err(|err| err.to_string()),
        ConsoleCommand::Picture(command) => apply_picture(session, command),
        ConsoleCommand::ClearChat => session
            .clear_chat()
            .map(|()| "Clearing the chat for everyone…".to_owned())
            .map_err(|err| err.to_string()),
        ConsoleCommand::Quit => Ok("Closing the room.".to_owned()),
    }
}
