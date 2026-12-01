mod beak;
mod support;

use coroom_desktop::ui::shots::ShotRenderer;
use iced_core::{Event, Point};

use support::{ACTIONS, SIZE, long_options, moved, press, release, run, run_long, theme};

fn renderer() -> Option<ShotRenderer> {
    ShotRenderer::new()
        .map_err(|err| eprintln!("no menu test: {err}"))
        .ok()
}

#[test]
fn menus_pick_on_release_not_on_press() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let option = Point::new(30.0, 44.0);
    let away = Point::new(300.0, 190.0);

    let picked = run(&mut renderer, &[moved(option), press(option)]);
    assert_eq!(picked, Vec::<String>::new(), "picked on press");

    let picked = run(
        &mut renderer,
        &[moved(option), press(option), release(option)],
    );
    assert_eq!(
        picked.len(),
        1,
        "releasing over an option picks it: {picked:?}"
    );
    assert!(ACTIONS.contains(&picked[0].as_str()), "{picked:?}");

    let picked = run(
        &mut renderer,
        &[moved(option), press(option), moved(away), release(away)],
    );
    assert_eq!(
        picked,
        Vec::<String>::new(),
        "picked although released outside"
    );
}

#[test]
fn the_scrollbar_of_a_long_menu_scrolls_and_picks_nothing() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let rail = Point::new(197.0, 195.0);
    let rail_up = Point::new(197.0, 192.0);
    let top = Point::new(30.0, 50.0);
    let options = long_options();

    let picked = run_long(
        &mut renderer,
        &[moved(rail), press(rail), moved(rail_up), release(rail_up)],
    );
    assert_eq!(
        picked,
        Vec::<String>::new(),
        "the scrollbar picked an option"
    );

    let picked = run_long(&mut renderer, &[moved(top), press(top), release(top)]);
    assert_eq!(picked, vec![options[0].clone()], "{picked:?}");

    let picked = run_long(
        &mut renderer,
        &[
            moved(rail),
            press(rail),
            release(rail),
            moved(top),
            press(top),
            release(top),
        ],
    );
    assert_eq!(picked.len(), 1, "{picked:?}");
    assert_ne!(
        picked[0], options[0],
        "the scrollbar did not scroll the list"
    );
}

#[test]
fn a_menu_closed_with_the_button_held_does_not_pick_on_the_next_open() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let header = Point::new(15.0, 12.0);
    let option = Point::new(30.0, 44.0);
    let away = Point::new(300.0, 190.0);
    let finger = (
        Event::Touch(iced_core::touch::Event::FingerPressed {
            id: iced_core::touch::Finger(0),
            position: away,
        }),
        away,
    );
    let picked = run(
        &mut renderer,
        &[
            moved(option),
            press(option),
            finger,
            release(away),
            moved(header),
            press(header),
            moved(option),
            release(option),
        ],
    );
    assert_eq!(
        picked,
        Vec::<String>::new(),
        "the press from the previous menu picked in the new one"
    );
}

#[test]
fn a_select_inside_a_collapse_opens() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let select = coroom_ui::widget::select(
        ACTIONS
            .iter()
            .map(|action| action.to_string())
            .collect::<Vec<_>>(),
        Some(ACTIONS[0].to_owned()),
        |action| action,
    );
    let folded = coroom_ui::animate::Collapse::new(select, 1.0);
    let header = Point::new(15.0, 15.0);
    let option = Point::new(30.0, 80.0);
    let (picked, _) = renderer.interact(
        folded.into(),
        SIZE,
        &theme(),
        &[
            moved(header),
            press(header),
            release(header),
            moved(option),
            press(option),
            release(option),
        ],
    );
    assert_eq!(picked.len(), 1, "the select opened and picked: {picked:?}");
}
