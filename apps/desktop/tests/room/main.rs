mod rows;
mod support;

use coroom_desktop::ui::app::Message;
use coroom_desktop::ui::screens::host::{self, Person};
use coroom_desktop::ui::shots::{NARROW, SIZE, ShotRenderer, WIDE};
use coroom_session::GuestId;
use iced_core::Size;

use rows::data_does_not_move_the_rows;
use support::{measure, open, room_scene};

#[test]
fn people_rows_stay_put() {
    let mut shots = match ShotRenderer::new() {
        Ok(shots) => shots,
        Err(err) => {
            eprintln!("no room test: {err}");
            return;
        }
    };
    for (width, height) in [WIDE, SIZE, NARROW] {
        let mut app = room_scene();
        app.window = Size::new(width as f32, height as f32);
        assert!(
            open(&app).is_empty(),
            "{width}: everything closed when the room opens"
        );
        data_does_not_move_the_rows(&mut shots, &mut app, &format!("{width} closed"));

        let closed = measure(shots.renderer(), &mut app);
        app.update(Message::Host(host::Msg::Expand(Person::Guest(GuestId(1)))));
        assert_eq!(open(&app), [Person::Guest(GuestId(1))], "{width}: open");
        let expanded = measure(shots.renderer(), &mut app);
        assert_eq!(closed[..2], expanded[..2], "{width}: you and Bea, in place");
        assert!(
            expanded[2].1.y > closed[2].1.y,
            "{width}: Carla moves down with the expanded row"
        );
        assert_eq!(
            closed[2].1.height, expanded[2].1.height,
            "{width}: same height"
        );
        data_does_not_move_the_rows(&mut shots, &mut app, &format!("{width} open"));

        app.update(Message::Host(host::Msg::Expand(Person::Guest(GuestId(1)))));
        assert!(open(&app).is_empty(), "{width}: closed by the user");
        assert_eq!(
            closed,
            measure(shots.renderer(), &mut app),
            "{width}: as before"
        );
    }
}
