use iced_core::Renderer as _;

use super::*;
use crate::clip::DropEvent;
use chat::{Large, PictureMsg};

impl Ready {
    pub(crate) fn drag(&mut self, event: DropEvent) {
        self.app.now = Instant::now();
        let drag = PictureMsg::Drag(event);
        self.dispatch(Message::Chat(chat::Msg::Picture(drag)));
        self.window.request_redraw();
    }

    pub(crate) fn paste_text(&mut self, late: bool) {
        let found = self.clipboard.read(Kind::Standard);
        let text = PictureMsg::Text { found, late };
        self.dispatch(Message::Chat(chat::Msg::Picture(text)));
    }

    pub(crate) fn upload(&mut self, mut large: Large) {
        let notify = self.backend.notify();
        let id = large.id;
        let handle = large.still.handle.clone();
        self.renderer.allocate_image(&handle, move |allocation| {
            let held = allocation
                .map_err(|err| tracing::warn!(error = %err, "image not uploaded"))
                .ok()
                .map(|allocation| {
                    large.still.allocation = Some(allocation);
                    large
                });
            let uploaded = PictureMsg::Uploaded(id, held);
            notify(Message::Chat(chat::Msg::Picture(uploaded)));
        });
    }
}
