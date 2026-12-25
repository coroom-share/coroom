use coroom_session::remote::{ChatImageFormat, ChatImageState, ChatPicture, ChatPreview};

use super::*;
use crate::events::{Chat, ImageProgress, UiEvent};

#[test]
fn a_received_image_brings_its_blurred_preview() {
    let image = line_image(&ChatPicture {
        id: id(1),
        format: ChatImageFormat::Gif,
        width: 320,
        height: 200,
        bytes: 9000,
        preview: ChatPreview {
            width: 1,
            height: 1,
            rgb: vec![0x11, 0x22, 0x33],
        },
    });
    assert_eq!((image.format, image.width, image.height), ("gif", 320, 200));
    assert_eq!(image.progress, ImageProgress::at("waiting"));
    let pixels = image.preview.width * image.preview.height;
    assert_eq!(image.preview.argb.len(), pixels as usize);
    assert!(
        image
            .preview
            .argb
            .iter()
            .all(|&argb| argb == 0xff11_2233_u32 as i32)
    );
}

#[test]
fn progress_counts_only_while_something_travels() {
    let moving = ChatImageState::Fetching {
        received: 3,
        total: 8,
    };
    assert_eq!(
        progress(moving),
        ImageProgress {
            state: "fetching",
            done: 3,
            total: 8
        }
    );
    assert_eq!(progress(ChatImageState::Gone), ImageProgress::at("gone"));
    assert_eq!(progress(ChatImageState::Ready), ImageProgress::at("ready"));
}

#[test]
fn the_interface_reads_these_fields() {
    let image = own_image("7".to_owned(), &picture(Format::Jpeg), "sending");
    let line = Chat {
        guest: 2,
        name: "Ana".to_owned(),
        text: String::new(),
        at_unix_ms: 1,
        own: true,
        image: Some(image),
    };
    let json = serde_json::to_value(UiEvent::Chat(line)).expect("json");
    assert_eq!(json["type"], "chat");
    let shown = &json["image"];
    assert_eq!(shown["id"], "7");
    assert_eq!(shown["format"], "jpeg");
    assert_eq!(
        (&shown["width"], &shown["height"]),
        (&1200.into(), &800.into())
    );
    assert!(shown["preview"]["width"].is_u64() && shown["preview"]["height"].is_u64());
    assert!(shown["preview"]["argb"][0].is_i64());

    let moved = UiEvent::ChatImage {
        id: "7".to_owned(),
        progress: ImageProgress {
            state: "sending",
            done: 1,
            total: 2,
        },
    };
    assert_eq!(
        serde_json::to_value(moved).expect("json"),
        serde_json::json!({
            "type": "chat_image",
            "id": "7",
            "progress": {"state": "sending", "done": 1, "total": 2},
        })
    );

    let mut outbox = Outbox::default();
    outbox
        .add(3, picture(Format::Gif))
        .expect("room in the tray");
    let queue = serde_json::to_value(outbox.event()).expect("json");
    assert_eq!(queue["type"], "chat_outbox");
    let waiting = &queue["images"][0];
    assert_eq!(
        (&waiting["key"], &waiting["image"]["id"]),
        (&3.into(), &"3".into())
    );
    assert_eq!(waiting["text"], "");
    assert_eq!(waiting["image"]["progress"]["state"], "tray");
    assert!(waiting["error"].is_null());
}
