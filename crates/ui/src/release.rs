use crate::Element;

mod menu;
mod state;
mod widget;

pub struct ReleaseToPick<'a, Message> {
    content: Element<'a, Message>,
}

pub fn release_to_pick<'a, Message>(
    content: impl Into<Element<'a, Message>>,
) -> ReleaseToPick<'a, Message> {
    ReleaseToPick {
        content: content.into(),
    }
}

impl<'a, Message: 'a> From<ReleaseToPick<'a, Message>> for Element<'a, Message> {
    fn from(widget: ReleaseToPick<'a, Message>) -> Self {
        Element::new(widget)
    }
}
