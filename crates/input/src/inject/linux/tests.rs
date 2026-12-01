use super::*;

const MS: Duration = Duration::from_millis(1);

mod batch;
mod rumble;
mod uinput;

fn region(x: u32, width: u32, mapping_id: Option<&str>) -> reis::event::Region {
    reis::event::Region {
        x,
        y: 0,
        width,
        height: 1080,
        scale: 1.0,
        mapping_id: mapping_id.map(str::to_owned),
    }
}

#[test]
fn the_pointer_goes_to_the_shared_monitor_with_two_monitors() {
    let regions = [
        region(0, 2560, Some("left")),
        region(2560, 1920, Some("right")),
    ];
    let by_id = PointerArea::Monitor {
        x: 0,
        y: 0,
        mapping_id: Some("right".to_owned()),
    };
    let (found, exact) = monitor_region(&regions, &by_id).expect("region");
    assert!(exact);
    assert_eq!(found.x, 2560, "the mapping_id wins over the position");
    let by_position = PointerArea::Monitor {
        x: 2560,
        y: 0,
        mapping_id: None,
    };
    let (found, exact) = monitor_region(&regions, &by_position).expect("region");
    assert!(exact);
    assert_eq!(found.x, 2560);
    let unknown = PointerArea::Monitor {
        x: 5000,
        y: 0,
        mapping_id: Some("other".to_owned()),
    };
    let (found, exact) = monitor_region(&regions, &unknown).expect("region");
    assert!(!exact);
    assert_eq!(found.x, 0);
    let unmatched = PointerArea::Monitor {
        x: 0,
        y: 0,
        mapping_id: Some("other".to_owned()),
    };
    let (found, exact) = monitor_region(&regions, &unmatched).expect("region");
    assert!(!exact);
    assert_eq!(found.x, 0);
    assert!(monitor_region(&[], &PointerArea::Unknown).is_none());
}

#[test]
fn window_positions_turn_into_motion() {
    let start = Instant::now();
    let mut pointer = WindowPointer::default();
    let size = (800, 600);
    assert_eq!(
        pointer.motion((100, 100), size, None, start),
        None,
        "without a cursor, the first is the reference"
    );
    assert_eq!(pointer.motion((100, 100), size, None, start), None);
    let mut pointer = WindowPointer::default();
    pointer.motion((0, 0), size, None, start);
    assert_eq!(
        pointer.motion((u16::MAX, u16::MAX / 2), size, None, start),
        Some((800, 300))
    );
    assert_eq!(
        pointer.motion((0, 0), size, None, start),
        Some((-800, -300))
    );
}

#[test]
fn a_pointer_moved_on_the_host_is_followed_after_a_pause() {
    let start = Instant::now();
    let size = (u32::from(u16::MAX), u32::from(u16::MAX));
    let mut pointer = WindowPointer::default();
    pointer.motion((0, 0), size, Some((0, 0)), start);
    assert_eq!(
        pointer.motion((60000, 60000), size, None, start),
        Some((60000, 60000))
    );
    let later = start + WINDOW_RESYNC;
    assert_eq!(
        pointer.motion((59990, 60000), size, Some((32768, 32768)), later),
        Some((27222, 27232))
    );
    assert_eq!(
        pointer.motion((60000, 60000), size, Some((32768, 32768)), later),
        Some((10, 0))
    );
}

#[test]
fn absolute_positions_carry_their_relative_step() {
    let mut last = None;
    assert_eq!(
        relative_step(&mut last, (100.0, 100.0)),
        None,
        "no reference"
    );
    last = Some((100.0, 100.0));
    assert_eq!(relative_step(&mut last, (100.4, 100.0)), None);
    assert_eq!(relative_step(&mut last, (110.0, 95.0)), Some((10, -5)));
    let mut last = Some((0.0, 0.0));
    let moved: i32 = (1..=10)
        .filter_map(|i| relative_step(&mut last, (f64::from(i) * 0.4, 0.0)))
        .map(|(dx, _)| dx)
        .sum();
    assert_eq!(moved, 4);
}

#[test]
fn a_stale_host_cursor_is_ignored_while_moving() {
    let start = Instant::now();
    let size = (u32::from(u16::MAX), u32::from(u16::MAX));
    let mut pointer = WindowPointer::default();
    pointer.motion((0, 0), size, Some((0, 0)), start);
    let soon = start + Duration::from_millis(5);
    assert_eq!(
        pointer.motion((10, 0), size, Some((0, 0)), start),
        Some((10, 0))
    );
    assert_eq!(
        pointer.motion((20, 0), size, Some((0, 0)), soon),
        Some((10, 0))
    );
}
