use iced_core::widget::operation::Scrollable;
use iced_core::widget::{Id, Operation};
use iced_core::{Rectangle, Vector};

use super::*;

#[derive(Debug, Default)]
pub struct Sight {
    list: Option<(Rectangle, Vector)>,
    places: Vec<Id>,
}

impl Operation for Sight {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _content: Rectangle,
        moved: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.list = Some((bounds, moved));
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let (Some(id), Some((list, moved))) = (id, self.list)
            && (bounds - moved).intersects(&list)
        {
            self.places.push(id.clone());
        }
    }
}

pub fn in_sight(app: &App, look: impl FnOnce(&mut Sight)) -> Option<Message> {
    let pictures = &app.chat.pictures;
    if pictures.seen.is_empty() && pictures.shown.is_empty() {
        return None;
    }
    let mut sight = Sight::default();
    look(&mut sight);
    let there = |seen: &Seen| sight.places.contains(&seen.place);
    let found: BTreeSet<ChatImageId> = pictures
        .seen
        .iter()
        .filter(|(_, seen)| there(seen))
        .map(|(id, _)| *id)
        .collect();
    (found != pictures.shown).then(|| Message::Chat(Msg::Picture(PictureMsg::InSight(found))))
}
