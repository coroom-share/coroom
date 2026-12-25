use coroom_session::remote::ChatImageId;

use super::*;

fn send(path: &str, text: &str) -> PictureCommand {
    PictureCommand::Send {
        path: path.into(),
        text: text.to_owned(),
    }
}

#[test]
fn both_consoles_read_the_picture_commands() {
    let id = ChatImageId([0xab; 16]);
    let hex = "ab".repeat(16);
    assert_eq!(
        parse_console("image shot.png"),
        Ok(Some(ConsoleCommand::Picture(send("shot.png", ""))))
    );
    assert_eq!(
        parse_join_console(" IMAGE \"my shots/one two.png\"  look   at this "),
        Ok(JoinCommand::Picture(send(
            "my shots/one two.png",
            "look   at this"
        )))
    );
    assert_eq!(
        parse_console(&format!("save-image {hex} \"out dir/a.png\"")),
        Ok(Some(ConsoleCommand::Picture(PictureCommand::Save {
            id,
            path: "out dir/a.png".into()
        })))
    );
    assert_eq!(
        parse_join_console(&format!("cancel-image {hex}")),
        Ok(JoinCommand::Picture(PictureCommand::Cancel(id)))
    );
    assert_eq!(
        parse_console("say image shot.png"),
        Ok(Some(ConsoleCommand::Say("image shot.png".to_owned())))
    );
    let err = |line: &str| parse_console(line).expect_err(line);
    assert!(err("image").contains("the file is missing: image PATH [TEXT]"));
    assert!(err("image \"unclosed.png").contains("closing quote"));
    assert!(err("save-image").contains("save-image ID PATH"));
    assert!(err("save-image zz out.png").contains("is not a picture identifier"));
    assert!(err(&format!("save-image {hex}")).contains("the file is missing"));
    assert!(err(&format!("save-image {hex} a.png b.png")).contains("'b.png' is extra"));
    assert!(err("cancel-image").contains("cancel-image ID"));
    assert!(err(&format!("cancel-image {hex} now")).contains("'now' is extra"));
    assert!(
        parse_join_console("cancel-image 12")
            .unwrap_err()
            .contains("is not a picture identifier")
    );
    for help in [CONSOLE_HELP, JOIN_CONSOLE_HELP] {
        for command in ["image PATH [TEXT]", "save-image ID PATH", "cancel-image ID"] {
            assert!(help.contains(command), "{command}");
        }
    }
}
