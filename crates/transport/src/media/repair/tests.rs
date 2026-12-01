use super::{FEC_FLOOR_MIN_OBJECTS, MAX_REPAIR_RATIO, floor_repairs};

#[test]
fn the_fec_floor_only_adds_a_symbol_to_groups_of_four_or_more() {
    assert_eq!(floor_repairs(1, 0, true), 0);
    assert_eq!(floor_repairs(3, 0, true), 0);
    assert_eq!(floor_repairs(4, 0, true), 1);
    assert_eq!(floor_repairs(40, 0, true), 1);
    assert_eq!(floor_repairs(40, 12, true), 12);
    assert_eq!(floor_repairs(40, 0, false), 0);
    assert!(1.0 / FEC_FLOOR_MIN_OBJECTS as f64 <= MAX_REPAIR_RATIO);
}
