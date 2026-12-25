use coroom_session::remote::ChatImageFailure;

use super::sending::*;
use super::steps::*;
use super::*;
use crate::ui::screens::chat::{ChatImageState, DropEvent, PictureMsg};
use crate::ui::screens::{guest, host};
use crate::ui::shots::Builder;

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("14-chat-image", |app| {
        guest_room(app);
        pictures(app);
    }),
    ("14-chat-image-tray", |app| {
        guest_room(app);
        tray(app);
    }),
    ("14-chat-image-full", |app| {
        guest_room(app);
        full(app);
    }),
    ("14-chat-image-sending", |app| {
        guest_room(app);
        sending(app);
    }),
    ("14-chat-image-failed", |app| {
        guest_room(app);
        failed(app);
    }),
    ("14-chat-image-arriving", |app| {
        guest_room(app);
        arriving(app);
    }),
    ("14-chat-image-gone", |app| {
        guest_room(app);
        gone(app);
    }),
    ("14-chat-image-broken", |app| {
        guest_room(app);
        broken(app);
    }),
    ("14-chat-image-drop", |app| {
        guest_room(app);
        pictures(app);
        tell(app, PictureMsg::Drag(DropEvent::Entered));
    }),
    ("14-chat-image-viewer", |app| {
        guest_room(app);
        viewer(app);
    }),
    ("14-chat-image-viewer-arriving", |app| {
        guest_room(app);
        arriving(app);
        tell(app, PictureMsg::Open(Sample::map(1).id));
        app.overlay_since = None;
    }),
    ("14-chat-image-viewer-failed", |app| {
        guest_room(app);
        gone(app);
        lose(app, ChatImageState::Failed(ChatImageFailure::Fetch));
    }),
    ("14-chat-image-viewer-gone", |app| {
        guest_room(app);
        gone(app);
        lose(app, ChatImageState::Gone);
    }),
    ("14-chat-image-keys", |app| {
        guest_room(app);
        app.chat.ready = false;
    }),
    ("14-chat-image-notice", |app| {
        guest_room(app);
        app.update(Message::Guest(guest::Msg::ClosePanel));
        notices(app);
        guest::shots::settled(app);
    }),
    ("14-chat-image-host", |app| {
        host::shots::host_room(app);
        pictures(app);
    }),
    ("14-chat-image-host-tray", |app| {
        host::shots::host_room(app);
        tray(app);
    }),
    ("14-chat-image-host-full", |app| {
        host::shots::host_room(app);
        full(app);
    }),
    ("14-chat-image-host-sending", |app| {
        host::shots::host_room(app);
        sending(app);
    }),
    ("14-chat-image-host-failed", |app| {
        host::shots::host_room(app);
        failed(app);
    }),
    ("14-chat-image-host-arriving", |app| {
        host::shots::host_room(app);
        arriving(app);
    }),
    ("14-chat-image-host-gone", |app| {
        host::shots::host_room(app);
        gone(app);
    }),
    ("14-chat-image-host-broken", |app| {
        host::shots::host_room(app);
        broken(app);
    }),
    ("14-chat-image-host-drop", |app| {
        host::shots::host_room(app);
        pictures(app);
        tell(app, PictureMsg::Drag(DropEvent::Entered));
    }),
    ("14-chat-image-host-viewer", |app| {
        host::shots::host_room(app);
        viewer(app);
    }),
];
