use std::fs::OpenOptions;
use std::io::Write;

use coroom_session::remote::{ChatImageId, ChatImageState};

use super::*;
use crate::clip::{self, Offered};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureCommand {
    Send { path: PathBuf, text: String },
    Save { id: ChatImageId, path: PathBuf },
    Cancel(ChatImageId),
}

fn take_path<'a>(rest: &'a str, usage: &str) -> Result<(PathBuf, &'a str), String> {
    let rest = rest.trim_start();
    let (path, after) = match rest.strip_prefix('"') {
        Some(quoted) => quoted
            .split_once('"')
            .ok_or_else(|| format!("the file's closing quote is missing: {usage}"))?,
        None => rest.split_once(char::is_whitespace).unwrap_or((rest, "")),
    };
    if path.is_empty() {
        return Err(format!("the file is missing: {usage}"));
    }
    Ok((PathBuf::from(path), after.trim()))
}

fn image_id(text: &str, usage: &str) -> Result<ChatImageId, String> {
    if text.is_empty() {
        return Err(format!("the picture's identifier is missing: {usage}"));
    }
    text.parse()
        .map_err(|_| format!("'{text}' is not a picture identifier (copy it from its chat line)"))
}

fn nothing_else(extra: &str) -> Result<(), String> {
    match extra.split_whitespace().next() {
        Some(extra) => Err(format!("'{extra}' is extra in the command")),
        None => Ok(()),
    }
}

pub(crate) fn picture_command(line: &str) -> Result<Option<PictureCommand>, String> {
    let line = line.trim();
    let (command, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim_start();
    let command = match command.to_ascii_lowercase().as_str() {
        "image" => {
            let (path, text) = take_path(rest, "image PATH [TEXT]")?;
            PictureCommand::Send {
                path,
                text: text.to_owned(),
            }
        }
        "save-image" => {
            let usage = "save-image ID PATH";
            let (id, rest) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let id = image_id(id, usage)?;
            let (path, extra) = take_path(rest, usage)?;
            nothing_else(extra)?;
            PictureCommand::Save { id, path }
        }
        "cancel-image" => {
            let (id, extra) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let id = image_id(id, "cancel-image ID")?;
            nothing_else(extra)?;
            PictureCommand::Cancel(id)
        }
        _ => return Ok(None),
    };
    Ok(Some(command))
}

fn save(session: &RemoteSession, id: ChatImageId, path: &Path) -> Result<String, String> {
    let Some(bytes) = session.chat_image(id) else {
        return Err(match session.chat_image_state(id) {
            None => format!("there is no picture {id} in the chat"),
            Some(ChatImageState::Gone) => format!("picture {id} is no longer available"),
            Some(state) => {
                session.fetch_chat_image(id);
                format!(
                    "picture {id} is not here yet ({state}): asked for it, repeat the command \
                     when it is ready"
                )
            }
        });
    };
    let shown = path.display();
    let cannot = |err: std::io::Error| format!("cannot write {shown}: {err}");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(cannot)?;
    if let Err(err) = file.write_all(&bytes) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(cannot(err));
    }
    Ok(format!("Picture saved to {shown}."))
}

pub fn apply_picture(session: &RemoteSession, command: PictureCommand) -> Result<String, String> {
    match command {
        PictureCommand::Send { path, text } => {
            let picture = clip::load(Offered::File(path)).map_err(|err| err.to_string())?;
            let id = session
                .send_chat_image(&picture, &text)
                .map_err(|err| err.to_string())?;
            Ok(format!("Sending picture {id}…"))
        }
        PictureCommand::Save { id, path } => save(session, id, &path),
        PictureCommand::Cancel(id) => {
            session.cancel_chat_image(id);
            Ok(format!("Picture {id} is not sent any more."))
        }
    }
}
