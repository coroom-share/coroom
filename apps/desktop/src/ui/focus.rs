use iced_core::widget::Id;
use iced_core::widget::operation::{self, Focusable, Operation, Outcome};
use iced_core::{Rectangle, Renderer};
use iced_runtime::user_interface::UserInterface;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Focus {
    pub total: usize,
    pub focused: Option<usize>,
}

impl Operation for Focus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.focused = Some(self.total);
        }
        self.total += 1;
    }
}

fn run<M, T, R: Renderer>(
    interface: &mut UserInterface<'_, M, T, R>,
    renderer: &R,
    mut op: Box<dyn Operation>,
) {
    loop {
        interface.operate(renderer, op.as_mut());
        match op.finish() {
            Outcome::Chain(next) => op = next,
            Outcome::Some(()) | Outcome::None => return,
        }
    }
}

pub fn focus<M, T, R: Renderer>(interface: &mut UserInterface<'_, M, T, R>, renderer: &R) -> Focus {
    let mut focus = Focus::default();
    interface.operate(renderer, &mut focus);
    focus
}

pub fn move_focus<M, T, R: Renderer>(
    interface: &mut UserInterface<'_, M, T, R>,
    renderer: &R,
    backwards: bool,
) {
    let step = |interface: &mut UserInterface<'_, M, T, R>| {
        let op: Box<dyn Operation> = if backwards {
            Box::new(operation::focusable::focus_previous())
        } else {
            Box::new(operation::focusable::focus_next())
        };
        run(interface, renderer, op);
    };
    step(interface);
    let after = focus(interface, renderer);
    if after.focused.is_none() && after.total > 0 {
        step(interface);
    }
}
