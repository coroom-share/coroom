use coroom_desktop::ui::shots::ShotRenderer;
use coroom_ui::widget as ui;
use coroom_ui::{Element, Renderer};
use iced_core::widget::Id;
use iced_core::widget::operation::{self, Operation};
use iced_core::{Length, Rectangle, Size, Vector};
use iced_runtime::user_interface::{self, UserInterface};
use iced_widget::{Column, Space, container};

const VIEWPORT: Size = Size::new(600.0, 400.0);

struct Scroll {
    to: Option<f32>,
    offset: Option<f32>,
}

impl Operation for Scroll {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.offset.is_none() {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if self.offset.is_some() {
            return;
        }
        self.offset = Some(translation.y);
        if let Some(y) = self.to {
            state.scroll_to(operation::scrollable::AbsoluteOffset {
                x: None,
                y: Some(y),
            });
        }
    }
}

fn page(key: &'static str, banner: f32) -> Element<'static, ()> {
    let mut column = Column::new()
        .spacing(8)
        .push(Space::new().height(Length::Fixed(banner)));
    for _ in 0..10 {
        column = column.push(container(Space::new()).height(Length::Fixed(120.0)));
    }
    ui::page(key, column)
}

fn frame(
    renderer: &mut Renderer,
    cache: user_interface::Cache,
    element: Element<'static, ()>,
    to: Option<f32>,
) -> (f32, user_interface::Cache) {
    let mut interface = UserInterface::build(element, VIEWPORT, cache, renderer);
    let mut scroll = Scroll { to, offset: None };
    interface.operate(renderer, &mut scroll);
    (
        scroll.offset.expect("there is a scrollable"),
        interface.into_cache(),
    )
}

#[test]
fn what_you_look_at_stays_put_and_each_page_keeps_its_place() {
    let mut shots = match ShotRenderer::new() {
        Ok(shots) => shots,
        Err(err) => {
            eprintln!("no scroll test: {err}");
            return;
        }
    };
    let renderer = shots.renderer();
    let cache = user_interface::Cache::new();
    let (offset, cache) = frame(renderer, cache, page("home", 40.0), Some(400.0));
    assert_eq!(offset, 0.0, "opens at the top");
    let (offset, cache) = frame(renderer, cache, page("home", 40.0), None);
    assert_eq!(offset, 400.0);

    let (_, cache) = frame(renderer, cache, page("home", 140.0), None);
    let (offset, cache) = frame(renderer, cache, page("home", 140.0), None);
    assert_eq!(offset, 500.0, "the scroll follows what was in view");
    let (_, cache) = frame(renderer, cache, page("home", 40.0), None);
    let (offset, cache) = frame(renderer, cache, page("home", 40.0), None);
    assert_eq!(offset, 400.0);

    let (_, cache) = frame(renderer, cache, page("share", 40.0), None);
    let (offset, cache) = frame(renderer, cache, page("share", 40.0), Some(120.0));
    assert_eq!(offset, 0.0, "each page with its own scroll");
    let (offset, cache) = frame(renderer, cache, page("share", 40.0), None);
    assert_eq!(offset, 120.0);

    let (_, cache) = frame(renderer, cache, page("home", 40.0), None);
    let (offset, cache) = frame(renderer, cache, page("home", 40.0), None);
    assert_eq!(offset, 400.0, "Home where it was left");
    let (_, cache) = frame(renderer, cache, page("share", 40.0), None);
    let (offset, _) = frame(renderer, cache, page("share", 40.0), None);
    assert_eq!(offset, 120.0, "Share where it was left");
}
