use iced_core::Size;

use super::SharedWidest;

#[test]
fn shared_widest_grows_is_shared_and_resets_with_another_key() {
    let widest = SharedWidest::default();
    let copy = widest.clone();
    assert_eq!(
        widest.widen("# ms", Size::new(40.0, 20.0)),
        Size::new(40.0, 20.0)
    );
    assert_eq!(
        copy.widen("# ms", Size::new(30.0, 20.0)),
        Size::new(40.0, 20.0)
    );
    assert_eq!(copy.get("# ms"), Size::new(40.0, 20.0));
    assert_eq!(
        widest.widen("Measuring", Size::new(70.0, 20.0)),
        Size::new(70.0, 20.0)
    );
    assert_eq!(copy.get("# ms"), Size::ZERO);
    assert_eq!(
        copy.widen("# ms", Size::new(30.0, 20.0)),
        Size::new(30.0, 20.0)
    );
}
