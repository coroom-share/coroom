use super::*;

#[test]
fn only_unplugging_the_controller_in_use_is_reported() {
    let (mut pads, link, _) = pads();
    pads.set_slot(Some(2));
    pads.device_added(10, key("First"));
    pads.device_added(11, key("Second"));
    pads.set_choice(PadChoice::Pad(key("First")));
    pads.device_removed(11);
    assert!(
        link.unplugged.lock().unwrap().is_empty(),
        "not the one in use"
    );
    pads.set_choice(PadChoice::Auto);
    assert!(
        link.unplugged.lock().unwrap().is_empty(),
        "a choice is not an unplug"
    );
    pads.device_removed(10);
    assert_eq!(*link.unplugged.lock().unwrap(), [2]);
}
