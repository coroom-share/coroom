use ashpd::desktop::screencast::SourceType;

use crate::SharedArea;
use crate::pipewire::portal::shared_area;

#[test]
fn shared_area_follows_what_the_portal_reports() {
    assert_eq!(
        shared_area(
            Some(SourceType::Monitor),
            Some((2560, 0)),
            Some((1920, 1080)),
            Some("monitor-2")
        ),
        SharedArea::Monitor {
            x: 2560,
            y: 0,
            mapping_id: Some("monitor-2".to_owned())
        }
    );
    assert_eq!(
        shared_area(
            Some(SourceType::Window),
            Some((10, 20)),
            Some((800, 600)),
            None
        ),
        SharedArea::Window {
            width: 800,
            height: 600
        },
        "a window's position is no use for placing the pointer"
    );
    assert_eq!(
        shared_area(None, Some((-1920, 0)), None, None),
        SharedArea::Monitor {
            x: -1920,
            y: 0,
            mapping_id: None
        }
    );
    assert_eq!(shared_area(None, None, None, None), SharedArea::Unknown);
    assert_eq!(
        shared_area(Some(SourceType::Window), None, None, None),
        SharedArea::Unknown
    );
    assert_eq!(
        shared_area(
            Some(SourceType::Monitor),
            None,
            Some((1920, 1080)),
            Some("monitor-2")
        ),
        SharedArea::Monitor {
            x: 0,
            y: 0,
            mapping_id: Some("monitor-2".to_owned())
        },
        "without a position, the monitor is matched by its mapping_id"
    );
    assert_eq!(
        shared_area(None, None, None, Some("monitor-2")),
        SharedArea::Monitor {
            x: 0,
            y: 0,
            mapping_id: Some("monitor-2".to_owned())
        }
    );
    assert_eq!(
        shared_area(Some(SourceType::Window), None, None, Some("window-1")),
        SharedArea::Unknown,
        "a window is never a monitor"
    );
}
