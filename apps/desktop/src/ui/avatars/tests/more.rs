use super::*;

#[test]
fn room_members_bring_their_avatars_and_changes_reach_them() {
    use coroom_session::remote::{RoomMember, SessionEvent};
    let mut app = app();
    crate::ui::screens::guest::shots::video(&mut app);
    let member = |guest: u32, user: u64, avatar: Option<u64>| RoomMember {
        guest,
        leaf: guest,
        name: format!("Person {guest}"),
        you: false,
        user,
        avatar,
    };
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, 40, Some(41)),
        member(2, 50, None),
    ]))));
    assert!(
        effects.contains(&Effect::FetchAvatars(vec![(40, 41)])),
        "{effects:?}"
    );
    let effects = app.update(Message::Event(Event::Avatar {
        user: 50,
        avatar: Some(51),
    }));
    assert!(
        effects.contains(&Effect::FetchAvatars(vec![(50, 51)])),
        "{effects:?}"
    );
    let members = &app.guest.as_ref().expect("guest").members;
    assert_eq!(members[1].avatar, Some(51));
}

#[test]
fn changing_the_own_avatar_goes_through_the_picker_and_reports_back() {
    let mut app = app();
    app.account = Some(account());
    assert_eq!(
        app.update(Message::Avatar(Msg::Pick)),
        vec![Effect::PickAvatar]
    );
    assert!(
        app.update(Message::Event(Event::AvatarPicked(Ok(None))))
            .is_empty()
    );
    let path = PathBuf::from("/tmp/photo.png");
    let effects = app.update(Message::Event(Event::AvatarPicked(Ok(Some(path.clone())))));
    assert_eq!(effects, vec![Effect::UploadAvatar(path)]);
    assert!(app.avatars.busy);
    assert!(
        app.update(Message::Avatar(Msg::Pick)).is_empty(),
        "one at a time"
    );
    app.update(Message::Event(Event::AvatarChanged(Err(
        "the avatar must be a PNG image".to_owned(),
    ))));
    assert!(!app.avatars.busy);
    assert!(app.avatars.error.is_some());
    app.update(Message::Event(Event::AvatarChanged(Ok(Some(5)))));
    assert_eq!(app.account.as_ref().and_then(|a| a.avatar), Some(5));
    assert_eq!(
        app.update(Message::Avatar(Msg::Remove)),
        vec![Effect::RemoveAvatar]
    );
    app.update(Message::Event(Event::AvatarChanged(Ok(None))));
    assert_eq!(app.account.as_ref().and_then(|a| a.avatar), None);
}

#[test]
fn cached_avatars_are_loaded_without_a_session() {
    let dir = tempfile::tempdir().expect("directory");
    let cache = DiskCache::in_data_dir(dir.path());
    let png = {
        let image = image::RgbaImage::from_pixel(64, 64, image::Rgba([10, 20, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut out, image::ImageFormat::Png)
            .expect("PNG");
        out.into_inner()
    };
    let version =
        coroom_transport::proto::api::avatar_version(&coroom_transport::crypto::sha256(&png));
    cache.store(version, &png).expect("save");
    let (tx, rx) = std::sync::mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    let notify: Notify = std::sync::Arc::new(move |message| {
        let _ = tx.lock().expect("channel").send(message);
    });
    let wide = {
        let image = image::RgbaImage::from_pixel(64, 32, image::Rgba([10, 20, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut out, image::ImageFormat::Png)
            .expect("PNG");
        out.into_inner()
    };
    let wide_version =
        coroom_transport::proto::api::avatar_version(&coroom_transport::crypto::sha256(&wide));
    cache.store(wide_version, &wide).expect("save");
    fetch(
        None,
        &cache,
        vec![(4, version), (5, version + 1), (6, wide_version)],
        &notify,
    );
    let mut loaded = Vec::new();
    while let Ok(Message::Event(Event::AvatarLoaded { version, image })) = rx.try_recv() {
        loaded.push((version, image.map(|image| image.side())));
    }
    assert_eq!(
        loaded,
        vec![
            (version, Ok(64)),
            (wide_version, Err(Unavailable::Unusable)),
            (version + 1, Err(Unavailable::Unreachable)),
        ]
    );
}

#[test]
fn the_disk_cache_lives_in_the_data_directory() {
    let expected = DiskCache::in_data_dir(&crate::ui::settings::data_dir());
    assert_eq!(disk_cache().path(7), expected.path(7));
}
