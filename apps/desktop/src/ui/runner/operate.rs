use super::*;

impl Ready {
    pub(crate) fn focus_chat(&mut self, on: bool) {
        self.operate(if on {
            Box::new(operation::focusable::focus(Id::new(chat::INPUT_ID)))
        } else {
            Box::new(operation::focusable::unfocus())
        });
        if on {
            self.release_game_keys();
        }
    }

    pub(crate) fn operate(&mut self, mut op: Box<dyn operation::Operation>) {
        let mut interface = UserInterface::build(
            self.app.view(),
            self.viewport.logical_size(),
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        interface.operate(&self.renderer, op.as_mut());
        self.cache = interface.into_cache();
        self.window.request_redraw();
    }

    pub(crate) fn cursor_to_end(&mut self, id: &'static str) {
        let to_end = operation::text_input::move_cursor_to_end(Id::new(id));
        self.operate(Box::new(to_end));
    }
}
