use coroom_desktop::ui::app::{App, PAGE_ID, RAIL_ACCOUNT_ID, RAIL_ID, RAIL_MIC_ID};
use coroom_desktop::ui::shots;
use coroom_ui::Renderer;
use coroom_ui::widget as ui;
use iced_core::Rectangle;
use iced_core::widget::Id;
use iced_core::widget::operation::Operation;
use iced_runtime::user_interface::{Cache, UserInterface};

#[derive(Default)]
pub struct Bounds(pub Vec<(Id, Rectangle)>, pub Vec<(String, Rectangle)>);

impl Operation for Bounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(id) = id {
            self.0.push((id.clone(), bounds));
        }
    }

    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.1.push((text.to_owned(), bounds));
    }
}

pub fn measure(renderer: &mut Renderer, app: &App) -> Vec<(&'static str, Rectangle)> {
    let mut interface = UserInterface::build(app.view(), app.window, Cache::new(), renderer);
    let mut bounds = Bounds::default();
    interface.operate(renderer, &mut bounds);
    [PAGE_ID, RAIL_ID, RAIL_MIC_ID, RAIL_ACCOUNT_ID]
        .into_iter()
        .map(|name| {
            let id = Id::new(name);
            let rect = bounds
                .0
                .iter()
                .find(|(found, _)| *found == id)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{name:?} is missing from the interface"));
            (name, rect)
        })
        .collect()
}

pub fn scene(name: &str) -> App {
    shots::scene(name)
        .unwrap_or_else(|| panic!("scene {name:?}"))
        .app
}

pub fn room_scene() -> App {
    scene("09-room-open-light")
}

const DESTINATIONS: usize = 5;

const LABELS: [&str; 6] = ["Coroom", "Home", "Friends", "Room", "Settings", "Account"];

pub fn measure_items(renderer: &mut Renderer, app: &App) -> Vec<(String, Rectangle)> {
    let mut interface = UserInterface::build(app.view(), app.window, Cache::new(), renderer);
    let mut bounds = Bounds::default();
    interface.operate(renderer, &mut bounds);
    let find = |id: Id, name: &str| {
        bounds
            .0
            .iter()
            .find(|(found, _)| *found == id)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("{name:?} is missing from the interface"))
    };
    let rail = find(Id::new(RAIL_ID), RAIL_ID);
    let mut items = vec![(RAIL_ID.to_owned(), rail)];
    for index in 0..DESTINATIONS {
        let name = format!("icon {index}");
        items.push((name.clone(), find(ui::rail_glyph_id(index), &name)));
    }
    if ui::rail_is_wide(app.window.width) {
        for label in LABELS {
            let rect = bounds
                .1
                .iter()
                .find(|(text, rect)| text == label && rail.contains(rect.center()))
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("the label {label:?} is missing from the rail"));
            items.push((label.to_owned(), rect));
        }
    }
    items
}
