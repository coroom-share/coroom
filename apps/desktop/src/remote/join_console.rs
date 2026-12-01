use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinCommand {
    Say(String),
    Help,
    Quit,
}

pub const JOIN_CONSOLE_HELP: &str = "Commands (type one and press Enter):\n  say TEXT                 write in the room chat\n  quit                     leave the room (also Enter on an empty line)\n  help                     this help";

pub fn parse_join_console(line: &str) -> Result<JoinCommand, String> {
    if let Some(text) = say_text(line)? {
        return Ok(JoinCommand::Say(text));
    }
    let mut words = line.split_whitespace();
    let command = match words.next().map(str::to_ascii_lowercase).as_deref() {
        None | Some("quit" | "exit") => JoinCommand::Quit,
        Some("help" | "?") => JoinCommand::Help,
        Some(other) => {
            return Err(format!(
                "unknown command: '{other}'. Type `help` to see the commands."
            ));
        }
    };
    if let Some(extra) = words.next() {
        return Err(format!("'{extra}' is extra in the command"));
    }
    Ok(command)
}

pub fn run_join_console(session: &RemoteSession, lines: &Receiver<String>) {
    eprintln!("{JOIN_CONSOLE_HELP}");
    loop {
        if session.wait(Duration::from_millis(50)) {
            return;
        }
        loop {
            match lines.try_recv() {
                Ok(line) => match parse_join_console(&line) {
                    Ok(JoinCommand::Quit) => return,
                    Ok(JoinCommand::Help) => eprintln!("{JOIN_CONSOLE_HELP}"),
                    Ok(JoinCommand::Say(text)) => {
                        if let Err(err) = session.send_chat(&text) {
                            eprintln!("error: {err}");
                        }
                    }
                    Err(err) => eprintln!("error: {err}"),
                },
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    while !session.wait(Duration::from_millis(250)) {}
                    return;
                }
            }
        }
    }
}
