#[path = "common/settings.rs"]
mod support;

use coroom_session::codec::Codec;
use coroom_session::remote::SessionEvent;
use support::*;

const ENCODER: &str = "a very long encoder name that cannot fit in the source card at any width";

struct Texts(Vec<(Rectangle, String)>);

impl Operation for Texts {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.push((bounds, text.to_owned()));
    }
}

fn drawn(
    element: coroom_ui::Element<'_, Message>,
    renderer: &mut Renderer,
    size: Size,
) -> Rectangle {
    let mut interface = UserInterface::build(element, size, Cache::new(), renderer);
    let mut texts = Texts(Vec::new());
    interface.operate(renderer, &mut texts);
    texts
        .0
        .first()
        .map(|(bounds, _)| *bounds)
        .expect("the text is drawn")
}

#[test]
fn a_long_codec_line_is_cut_inside_the_source_card() {
    let Some(mut shots) = shots() else {
        return;
    };
    let mut app = scene("09-room-open");
    app.update(Message::Event(Event::Host(SessionEvent::VideoCodec {
        codec: Codec::Av1,
        detail: format!("encodes {ENCODER}"),
    })));
    let renderer = shots.renderer();
    let size = Size::new(SIZE.0 as f32, SIZE.1 as f32);
    let mut interface = UserInterface::build(app.view(), size, Cache::new(), renderer);
    let mut texts = Texts(Vec::new());
    interface.operate(renderer, &mut texts);
    let line = texts
        .0
        .iter()
        .find(|(_, text)| text.starts_with("AV1 by a very long"))
        .unwrap_or_else(|| panic!("the codec line is drawn: {:?}", texts.0));
    assert!(line.1.ends_with('…'), "the codec line is cut: {:?}", line.1);
    let rate = texts
        .0
        .iter()
        .find(|(bounds, text)| {
            text.starts_with(" · ") && (bounds.y - line.0.y).abs() < line.0.height
        })
        .unwrap_or_else(|| panic!("the rate follows the codec line: {:?}", texts.0));
    let natural = drawn(
        coroom_ui::widget::secondary(rate.1.clone()).into(),
        renderer,
        size,
    );
    assert!(
        rate.0.width + 0.5 >= natural.width,
        "the rate keeps its width next to the codec line: {:?} vs {natural:?}",
        rate.0
    );
    let chat = texts
        .0
        .iter()
        .find(|(_, text)| text.as_str() == "Room chat")
        .unwrap_or_else(|| panic!("the chat column is drawn: {:?}", texts.0));
    assert!(
        rate.0.x + rate.0.width <= chat.0.x,
        "the codec line and its rate stay inside the source card: {:?} vs {:?}",
        rate.0,
        chat.0
    );
}
