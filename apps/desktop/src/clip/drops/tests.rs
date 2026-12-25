use winit::event::DeviceId;

use super::*;

fn hovered(name: &str) -> WindowEvent {
    WindowEvent::HoveredFile(PathBuf::from(name))
}

fn dropped(name: &str) -> WindowEvent {
    WindowEvent::DroppedFile(PathBuf::from(name))
}

#[test]
fn files_dragged_over_the_window_enter_once_and_leave_once() {
    let mut drops = Drops::default();
    assert_eq!(drops.window_event(&WindowEvent::HoveredFileCancelled), None);
    assert_eq!(
        drops.window_event(&hovered("a.png")),
        Some(DropEvent::Entered)
    );
    assert_eq!(drops.window_event(&hovered("b.png")), None);
    assert_eq!(drops.flush(), None);
    assert_eq!(
        drops.window_event(&WindowEvent::HoveredFileCancelled),
        Some(DropEvent::Left)
    );
    assert_eq!(drops.window_event(&WindowEvent::HoveredFileCancelled), None);
    assert_eq!(drops.flush(), None);
}

#[test]
fn the_files_of_one_drop_come_together_and_the_next_drag_enters_again() {
    let mut drops = Drops::default();
    drops.window_event(&hovered("a.png"));
    drops.window_event(&hovered("b.gif"));
    assert_eq!(drops.window_event(&dropped("a.png")), None);
    assert_eq!(drops.window_event(&dropped("b.gif")), None);
    assert_eq!(
        drops.flush(),
        Some(DropEvent::Dropped(vec![
            Offered::File("a.png".into()),
            Offered::File("b.gif".into()),
        ]))
    );
    assert_eq!(drops.flush(), None);
    assert_eq!(
        drops.window_event(&hovered("c.png")),
        Some(DropEvent::Entered)
    );
    assert_eq!(drops.window_event(&WindowEvent::Focused(true)), None);
}

#[test]
fn a_moving_pointer_ends_a_drag_that_never_said_so() {
    let mut drops = Drops::default();
    let moved = WindowEvent::CursorMoved {
        device_id: DeviceId::dummy(),
        position: (0.0, 0.0).into(),
    };
    assert_eq!(drops.window_event(&moved), None);
    drops.window_event(&hovered("a.png"));
    assert_eq!(drops.window_event(&moved), Some(DropEvent::Left));
    drops.window_event(&dropped("a.png"));
    assert_eq!(drops.window_event(&moved), None);
    assert!(drops.flush().is_some(), "a drop counts after the exit too");
}

#[test]
fn the_window_takes_no_file_events_from_winit_on_linux() {
    let mut drops = Drops::of_window();
    let entered = drops.window_event(&hovered("a.png"));
    assert_eq!(entered.is_none(), cfg!(target_os = "linux"));
    assert_eq!(drops.window_event(&dropped("a.png")), None);
    assert_eq!(drops.flush().is_none(), cfg!(target_os = "linux"));
}
