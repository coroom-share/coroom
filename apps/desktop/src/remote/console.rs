use super::{PictureCommand, picture_command};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutoAllow {
    pub keyboard_mouse: bool,
    pub gamepad: bool,
}

impl AutoAllow {
    pub fn parse(text: &str) -> Result<AutoAllow, String> {
        let mut out = AutoAllow::default();
        for part in text
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
        {
            match part {
                "kbm" => out.keyboard_mouse = true,
                "pad" => out.gamepad = true,
                other => {
                    return Err(format!(
                        "unknown permission in --auto-allow: {other} (use kbm, pad or kbm,pad)"
                    ));
                }
            }
        }
        Ok(out)
    }

    pub fn is_empty(&self) -> bool {
        !self.keyboard_mouse && !self.gamepad
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    KeyboardMouse,
    Pad(u8),
    Raw,
    Voice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revoke {
    KeyboardMouse,
    Pad,
    Raw,
    Voice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsoleCommand {
    Invite(String),
    Help,
    List,
    Allow(u32, Grant),
    Deny(u32, Revoke),
    Pause,
    Resume,
    Kick(u32),
    Say(String),
    Picture(PictureCommand),
    ClearChat,
    Quit,
}

pub const CONSOLE_HELP: &str = "Commands (type one and press Enter):\n  list                     guests, permissions and the latency of their input\n  allow N kbm              keyboard and mouse for guest N\n  allow N pad SLOT         gamepad in that slot (1 to COROOM_MAX_GAMEPADS, 4 by default)\n  allow N raw              their gamepad as is, with its VID/PID and descriptor (default)\n  allow N voice            voice: talks to the room (always hears it; has it on joining unless --guests-muted)\n  deny N kbm|pad|voice     remove that permission\n  deny N raw               their gamepad, converted to Xbox 360\n  pause / resume           pause or resume everyone's input (paused, everything is released)\n  kick N                   kick guest N (rotates the room keys)\n  invite NAME              invite an online friend to the room\n  say TEXT                 write in the room chat\n  image PATH [TEXT]        send a picture to the room chat (quote a path with spaces)\n  save-image ID PATH       save a picture of the chat to a new file (ID as its chat line shows it)\n  cancel-image ID          stop sending a picture\n  clear-chat               clear the chat for everyone\n  quit                     close the room and leave\n  help                     this help";

pub(crate) fn guest_number(text: Option<&str>) -> Result<u32, String> {
    let text = text.ok_or("the guest number is missing (see it with `list`)")?;
    text.parse::<u32>()
        .map_err(|_| format!("'{text}' is not a guest number"))
}

pub(crate) fn say_text(line: &str) -> Result<Option<String>, String> {
    let line = line.trim_start();
    let (command, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    if !matches!(command.to_lowercase().as_str(), "say") {
        return Ok(None);
    }
    let text = rest.trim();
    if text.is_empty() {
        return Err("the text is missing: say TEXT".to_owned());
    }
    Ok(Some(text.to_owned()))
}

pub fn parse_console(line: &str) -> Result<Option<ConsoleCommand>, String> {
    if let Some(text) = say_text(line)? {
        return Ok(Some(ConsoleCommand::Say(text)));
    }
    if let Some(command) = picture_command(line)? {
        return Ok(Some(ConsoleCommand::Picture(command)));
    }
    let mut words = line.split_whitespace();
    let Some(command) = words.next() else {
        return Ok(None);
    };
    let command = match command.to_ascii_lowercase().as_str() {
        "help" | "?" => ConsoleCommand::Help,
        "list" | "ls" => ConsoleCommand::List,
        "pause" => ConsoleCommand::Pause,
        "resume" => ConsoleCommand::Resume,
        "quit" | "exit" => ConsoleCommand::Quit,
        "kick" => ConsoleCommand::Kick(guest_number(words.next())?),
        "clear-chat" => ConsoleCommand::ClearChat,
        "invite" => ConsoleCommand::Invite(
            words
                .next()
                .ok_or("the friend's name is missing: invite NAME")?
                .to_owned(),
        ),
        "allow" => {
            let guest = guest_number(words.next())?;
            let grant = match words.next() {
                Some("kbm") => Grant::KeyboardMouse,
                Some("voice") => Grant::Voice,
                Some("raw") => Grant::Raw,
                Some("pad") => {
                    let slot = words
                        .next()
                        .ok_or("the gamepad slot is missing: allow N pad SLOT")?;
                    Grant::Pad(
                        slot.parse::<u8>()
                            .map_err(|_| format!("'{slot}' is not a gamepad slot"))?,
                    )
                }
                Some(other) => {
                    return Err(format!("cannot grant '{other}' (kbm, pad, raw or voice)"));
                }
                None => {
                    return Err("what to grant is missing: kbm, pad SLOT, raw or voice".to_owned());
                }
            };
            ConsoleCommand::Allow(guest, grant)
        }
        "deny" => {
            let guest = guest_number(words.next())?;
            let revoke = match words.next() {
                Some("kbm") => Revoke::KeyboardMouse,
                Some("pad") => Revoke::Pad,
                Some("voice") => Revoke::Voice,
                Some("raw") => Revoke::Raw,
                Some(other) => {
                    return Err(format!("cannot remove '{other}' (kbm, pad, raw or voice)"));
                }
                None => return Err("what to remove is missing: kbm, pad, raw or voice".to_owned()),
            };
            ConsoleCommand::Deny(guest, revoke)
        }
        other => {
            return Err(format!(
                "unknown command: '{other}'. Type `help` to see the commands."
            ));
        }
    };
    if let Some(extra) = words.next() {
        return Err(format!("'{extra}' is extra in the command"));
    }
    Ok(Some(command))
}
