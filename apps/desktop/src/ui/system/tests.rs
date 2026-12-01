use super::*;

#[test]
fn missing_values_mean_full_motion() {
    assert_eq!(SystemAppearance::default().motion(), Motion::FULL);
    let reduced = SystemAppearance {
        reduced_motion: Some(true),
        animation_factor: Some(0.5),
        ..SystemAppearance::default()
    };
    assert!(reduced.motion().is_reduced());
    assert_eq!(reduced.motion().factor(), 0.5);
}

#[test]
fn the_kde_factor_comes_from_its_section() {
    let text = "[General]\nAnimationDurationFactor=3\n\n[KDE]\nLookAndFeelPackage=x\nAnimationDurationFactor=0.5\n";
    assert_eq!(factor_from_kdeglobals(text), Some(0.5));
    assert_eq!(
        factor_from_kdeglobals("[KDE]\nAnimationDurationFactor = 0\n"),
        Some(0.0)
    );
    assert_eq!(
        factor_from_kdeglobals("[General]\nAnimationDurationFactor=2\n"),
        None
    );
    assert_eq!(factor_from_kdeglobals(""), None);
}
