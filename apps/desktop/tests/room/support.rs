use coroom_desktop::ui::app::{App, Event, HostVoice, Message};
use coroom_desktop::ui::screens::host::{self, Person};
use coroom_desktop::ui::shots::scenes;
use coroom_session::remote::GuestStatus;
use coroom_ui::Renderer;
use iced_core::Rectangle;
use iced_core::widget::Id;
use iced_core::widget::operation::Operation;
use iced_runtime::user_interface::{Cache, UserInterface};

#[derive(Default)]
struct Bounds(Vec<(Id, Rectangle)>);

impl Operation for Bounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(id) = id {
            self.0.push((id.clone(), bounds));
        }
    }
}

fn people(app: &App) -> Vec<Person> {
    let room = app.host.room.as_ref().expect("open room");
    std::iter::once(Person::Me)
        .chain(room.guests.iter().map(|status| Person::Guest(status.guest)))
        .collect()
}

pub fn measure(renderer: &mut Renderer, app: &mut App) -> Vec<(Person, Rectangle)> {
    host::settle(app);
    let mut interface = UserInterface::build(app.view(), app.window, Cache::new(), renderer);
    let mut bounds = Bounds::default();
    interface.operate(renderer, &mut bounds);
    people(app)
        .into_iter()
        .map(|person| {
            let id = host::person_id(person);
            let rect = bounds
                .0
                .iter()
                .find(|(found, _)| *found == id)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("the row of {person:?} is missing"));
            (person, rect)
        })
        .collect()
}

pub fn room_scene() -> App {
    scenes()
        .into_iter()
        .find(|scene| scene.name == "09-room-open-light")
        .expect("open room scene")
        .app
}

pub fn guests(app: &App) -> Vec<GuestStatus> {
    app.host.room.as_ref().expect("room").guests.clone()
}

pub fn send(app: &mut App, list: Vec<GuestStatus>, talkers: Vec<u32>) {
    app.update(Message::Event(Event::HostGuests(
        list,
        HostVoice {
            enabled: true,
            mic_muted: false,
            talkers,
        },
    )));
}

pub fn open(app: &App) -> Vec<Person> {
    people(app)
        .into_iter()
        .filter(|person| {
            app.host
                .motion
                .people
                .get(person)
                .is_some_and(host::Fold::is_open)
        })
        .collect()
}
