use iced_core::mouse::{self, Click};
use iced_core::{Event, Point, Rectangle, Shell, keyboard};

use super::Selectable;
use super::state::State;
use super::text::{line_at, word_at};

impl<Message> Selectable<'_, Message> {
    pub(super) fn handle(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, Message>,
    ) {
        let relative = |point: Point| Point::ORIGIN + (point - bounds.position());

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let hovered = cursor
                    .position_over(bounds)
                    .and_then(|point| state.link_at(relative(point)));
                if hovered != state.hovered_link {
                    state.hovered_link = hovered;
                    shell.request_redraw();
                }
                if state.dragging
                    && let Some(point) = cursor.position()
                {
                    let head = state.offset_at(relative(point));
                    if state.select(state.anchor, head) {
                        state.reselect();
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(point) = cursor.position_over(bounds).filter(|point| {
                    state.over_text(relative(*point))
                        || (state.modifiers.shift() && state.selection().is_some())
                }) else {
                    if state.select(0, 0) {
                        state.reselect();
                        shell.request_redraw();
                    }
                    return;
                };
                let offset = state.offset_at(relative(point));
                let click = Click::new(point, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                state.pressed_link = None;
                let (anchor, head) = match click.kind() {
                    mouse::click::Kind::Single if state.modifiers.shift() => {
                        state.dragging = true;
                        (state.anchor, offset)
                    }
                    mouse::click::Kind::Single => {
                        state.dragging = true;
                        state.pressed_link = state.link_at(relative(point));
                        (offset, offset)
                    }
                    mouse::click::Kind::Double => {
                        state.dragging = false;
                        let word = word_at(&state.content, offset);
                        (word.start, word.end)
                    }
                    mouse::click::Kind::Triple => {
                        state.dragging = false;
                        let line = line_at(&state.content, offset);
                        (line.start, line.end)
                    }
                };
                if state.select(anchor, head) {
                    state.reselect();
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if !state.dragging {
                    return;
                }
                state.dragging = false;
                let pressed = state.pressed_link.take();
                if state.selection().is_none()
                    && let Some(link) = pressed
                    && pressed == state.hovered_link
                    && let (Some(on_link), Some((_, url))) = (&self.on_link, state.links.get(link))
                {
                    shell.publish(on_link(url.clone()));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if cursor.is_over(bounds)
                    && let (Some(on_copy), Some(text)) = (&self.on_copy, state.selected_text())
                {
                    shell.publish(on_copy(text));
                    shell.capture_event();
                }
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                ..
            }) => {
                let copy = modifiers.command()
                    && key
                        .to_latin(*physical_key)
                        .is_some_and(|c| c.eq_ignore_ascii_case(&'c'));
                if copy && let (Some(on_copy), Some(text)) = (&self.on_copy, state.selected_text())
                {
                    shell.publish(on_copy(text));
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }
}
