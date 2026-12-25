use coroom_desktop::remote::{
    JoinCommand, PictureCommand, apply_console, apply_picture, chat_line, parse_console,
    parse_join_console,
};
use coroom_session::Session;
use coroom_session::codec::picture::probe;
use coroom_session::remote::{ChatImageId, SessionEvent};

use crate::common::TestServer;
use crate::pictures::{picture, ready};
use crate::support::{chat_history, guest, host, room_code, serial, wait_event};

fn join_command(line: &str) -> PictureCommand {
    match parse_join_console(line) {
        Ok(JoinCommand::Picture(command)) => command,
        other => panic!("{line:?} is not a picture command: {other:?}"),
    }
}

#[test]
fn c_the_console_sends_saves_and_cancels_images() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let host_events = host.events();
    let code = room_code(&host);
    let mut first = guest(server.config(), &code);
    let first_events = first.events();
    assert!(chat_history(&first_events).is_empty());

    let dir = tempfile::tempdir().expect("temporary directory");
    let source = dir.path().join("my picture");
    std::fs::write(&source, picture(96, 64, 9).bytes).expect("write");
    let line = format!("image \"{}\"  from the console ", source.display());
    let command = parse_console(&line).expect("parse").expect("command");
    let nobody = |_: &str| Err("nobody".to_owned());
    let said = apply_console(&mut host, command, &nobody).expect("send");

    let line = wait_event(
        &first_events,
        "the message with the image",
        |event| match event {
            SessionEvent::ChatMessage(line) if line.image.is_some() => Some(line),
            _ => None,
        },
    );
    assert_eq!(line.text, "from the console");
    let printed = chat_line(&line);
    let hex = printed
        .split_whitespace()
        .find_map(|word| word.strip_suffix(']').filter(|hex| hex.len() == 32))
        .expect("the identifier closes the picture's label")
        .to_owned();
    assert_eq!(said, format!("Sending picture {hex}…"), "{printed}");
    let id: ChatImageId = hex.parse().expect("identifier");
    ready(&first_events, id);

    let target = dir.path().join("saved picture");
    let save = join_command(&format!("save-image {hex} \"{}\"", target.display()));
    let saved = apply_picture(&first, save.clone()).expect("save");
    assert!(saved.contains("saved picture"), "{saved}");
    let bytes = std::fs::read(&target).expect("read");
    assert_eq!(Some(&bytes), first.chat_image(id).as_deref());
    let size = probe(&bytes).map(|(_, width, height)| (width, height));
    assert_eq!(size, Ok((96, 64)));
    let again = apply_picture(&first, save).expect_err("never over a file");
    assert!(again.contains("cannot write"), "{again}");
    let unknown = join_command(&format!("save-image {} other", "ab".repeat(16)));
    let unknown = apply_picture(&first, unknown).expect_err("unknown");
    assert!(unknown.contains("there is no picture"), "{unknown}");

    let large = dir.path().join("large");
    std::fs::write(&large, picture(160, 120, 10).bytes).expect("write");
    let small = dir.path().join("small");
    std::fs::write(&small, picture(64, 48, 11).bytes).expect("write");
    let send = |path: &std::path::Path| {
        let send = join_command(&format!("image \"{}\"", path.display()));
        let said = apply_picture(&first, send).expect("send");
        let id = said.trim_start_matches("Sending picture ");
        id.trim_end_matches('…').to_owned()
    };
    let (ahead, behind) = (send(&large), send(&small));
    let cancel = join_command(&format!("cancel-image {behind}"));
    let said = apply_picture(&first, cancel.clone()).expect("it waits behind another");
    assert!(said.contains("is not sent any more"), "{said}");
    let cancelled: ChatImageId = behind.parse().expect("identifier");
    assert_eq!(first.chat_image_state(cancelled), None);
    let twice = apply_picture(&first, cancel).expect_err("nothing left to cancel");
    assert!(twice.contains("no picture"), "{twice}");
    let posted = join_command(&format!("cancel-image {hex}"));
    let posted = apply_picture(&first, posted).expect_err("it is in the chat");
    assert!(posted.contains("is in the chat"), "{posted}");
    let after = send(&small);
    let mut arrived = Vec::new();
    wait_event(
        &host_events,
        "the image sent after the cancelled one",
        |event| {
            let SessionEvent::ChatMessage(line) = event else {
                return None;
            };
            if line.own {
                return None;
            }
            let id = line.image.map(|image| image.id.to_string());
            arrived.extend(id.clone());
            (id == Some(after.clone())).then_some(())
        },
    );
    assert_eq!(arrived, [ahead, after], "the cancelled one never left");
    assert_eq!(host.chat_image_state(cancelled), None);
    let late = join_command(&format!("cancel-image {}", arrived[0]));
    let late = apply_picture(&first, late).expect_err("it was sent");
    assert!(late.contains("is in the chat"), "{late}");

    first.close();
    host.close();
    drop(server);
}
