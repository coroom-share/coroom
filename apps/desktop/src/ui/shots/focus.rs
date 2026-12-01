use super::*;

pub(crate) struct ScrollPage(pub(crate) f32, pub(crate) bool);

impl Operation for ScrollPage {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&iced_core::widget::Id>,
        bounds: iced_core::Rectangle,
        content_bounds: iced_core::Rectangle,
        _translation: iced_core::Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if !self.1 && content_bounds.height > bounds.height {
            self.1 = true;
            state.scroll_by(
                operation::scrollable::AbsoluteOffset { x: 0.0, y: self.0 },
                bounds,
                content_bounds,
            );
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusOrder {
    pub ids: Vec<Option<String>>,
    pub visited: Vec<Option<usize>>,
}

#[derive(Default)]
pub(crate) struct FocusRecorder {
    pub(crate) stops: Vec<(Option<String>, bool)>,
}

impl Operation for FocusRecorder {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        id: Option<&iced_core::widget::Id>,
        _bounds: iced_core::Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        let name = id.and_then(|id| {
            let debug = format!("{id:?}");
            let start = debug.find('"')? + 1;
            let end = debug.rfind('"')?;
            (end > start).then(|| debug[start..end].to_owned())
        });
        self.stops.push((name, state.is_focused()));
    }
}
