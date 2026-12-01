use coroom_crypto::SafetyNumber;
use coroom_crypto::safety::{SAFETY_NUMBER_GROUP_DIGITS, SAFETY_NUMBER_GROUPS};

const STABLE_ZERO_FF: &str =
    "49763 17516 19335 51288 83458 38183 72278 20773 54263 89490 00187 77551";

#[test]
fn is_symmetric_and_has_twelve_groups_of_five_digits() {
    let a = [1u8; 32];
    let b = [2u8; 32];
    let ab = SafetyNumber::between(&a, &b);
    assert_eq!(ab, SafetyNumber::between(&b, &a));
    let text = ab.to_string();
    let groups: Vec<&str> = text.split(' ').collect();
    assert_eq!(groups.len(), SAFETY_NUMBER_GROUPS);
    assert!(
        groups
            .iter()
            .all(|group| group.len() == SAFETY_NUMBER_GROUP_DIGITS
                && group.chars().all(|c| c.is_ascii_digit()))
    );
    assert_eq!(ab.digits().len(), 60);
    assert_eq!(ab.digits(), text.replace(' ', ""));
}

#[test]
fn differs_for_different_pairs() {
    let a = [1u8; 32];
    let b = [2u8; 32];
    let c = [3u8; 32];
    assert_ne!(SafetyNumber::between(&a, &b), SafetyNumber::between(&a, &c));
    assert_ne!(SafetyNumber::between(&a, &b), SafetyNumber::between(&b, &c));
}

#[test]
fn is_stable_across_versions() {
    let number = SafetyNumber::between(&[0u8; 32], &[0xffu8; 32]);
    assert_eq!(number.to_string(), STABLE_ZERO_FF);
}
