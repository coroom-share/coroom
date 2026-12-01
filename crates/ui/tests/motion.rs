use std::time::Duration;

use coroom_ui::motion::{Instant, Motion, Reveal, Token};
use coroom_ui::tokens::motion as token;

const ALL: [Token; 6] = [
    Token::Hover,
    Token::Press,
    Token::Quick,
    Token::Panel,
    Token::Screen,
    Token::Moment,
];
const MS: Duration = Duration::from_millis(1);

#[test]
fn an_animation_lasts_exactly_its_token() {
    let start = Instant::now();
    for token in ALL {
        let duration = token.duration();
        assert_eq!(Motion::FULL.duration(token), duration);
        let animation = Motion::FULL.enter(token, false).go(true, start);
        assert!(animation.is_animating(start + duration - MS), "{token:?}");
        assert!(!animation.is_animating(start + duration), "{token:?}");
        assert_eq!(animation.interpolate(0.0, 1.0, start + duration), 1.0);

        assert_eq!(Motion::OFF.duration(token), Duration::ZERO);
        let instant = Motion::OFF.enter(token, false).go(true, start);
        assert!(!instant.is_animating(start), "{token:?}");
        assert_eq!(instant.interpolate(0.0, 1.0, start), 1.0);
    }
}

#[test]
fn the_factor_scales_durations() {
    let slower = Motion::new(false, 2.0);
    assert_eq!(slower.duration(Token::Panel), Duration::from_millis(400));
    assert_eq!(slower.stagger(3), Duration::from_millis(180));
    let faster = Motion::FULL.with_factor(0.5);
    assert_eq!(faster.duration(Token::Screen), Duration::from_millis(130));
    assert_eq!(
        faster.exit_duration(Token::Panel),
        Duration::from_millis(70)
    );
    assert_eq!(Motion::new(false, f32::NAN), Motion::FULL);
    assert_eq!(Motion::new(false, -1.0), Motion::FULL);
    assert!(Motion::new(false, 0.0).is_off());
}

#[test]
fn reduced_motion_keeps_short_fades_and_drops_movement() {
    let reduced = Motion::REDUCED;
    assert_eq!(reduced.duration(Token::Hover), token::HOVER);
    assert!(reduced.duration(Token::Moment) <= token::QUICK);
    assert!(
        reduced.duration(Token::Screen) > Duration::ZERO,
        "the fade remains"
    );
    assert_eq!(reduced.slide(token::SLIDE), 0.0);
    assert_eq!(reduced.start_scale(0.94), 1.0);
    assert_eq!(reduced.press_scale(), 1.0);
    assert_eq!(reduced.stagger(5), Duration::ZERO);
    assert_eq!(Motion::FULL.slide(token::SLIDE), 36.0);
    assert_eq!(Motion::FULL.press_scale(), 0.96);
    assert_eq!(Motion::OFF.slide(token::SLIDE), 0.0);

    let start = Instant::now();
    let mut screen = Reveal::new(reduced, Token::Screen, false);
    screen.show(start);
    let middle = start + reduced.duration(Token::Screen) / 2;
    assert!(screen.is_animating(middle), "it fades");
    assert!(screen.progress(middle) > 0.0);
    assert_eq!(screen.offset(middle, token::SLIDE), 0.0, "without sliding");
    assert_eq!(screen.scale(middle, 0.94), 1.0, "without scaling");

    let mut full = Reveal::new(Motion::FULL, Token::Screen, false);
    full.show(start);
    assert!(full.offset(start + MS, token::SLIDE) > 30.0);
    assert!(full.scale(start + MS, 0.94) < 0.95);
}

#[test]
fn the_exit_takes_seventy_percent_of_the_entry() {
    for token in ALL {
        let entry = Motion::FULL.duration(token);
        assert_eq!(Motion::FULL.exit_duration(token), entry * 7 / 10);
    }
    assert_eq!(
        Motion::FULL.exit_duration(Token::Panel),
        Duration::from_millis(140)
    );
    let start = Instant::now();
    let exit = Motion::FULL.exit(Token::Panel, true).go(false, start);
    assert!(exit.is_animating(start + Duration::from_millis(139)));
    assert!(!exit.is_animating(start + Duration::from_millis(140)));

    let mut panel = Reveal::new(Motion::FULL, Token::Panel, false);
    panel.show(start);
    let shown = start + token::PANEL;
    assert!(panel.is_animating(shown - MS));
    assert!(!panel.is_animating(shown));
    assert_eq!(panel.progress(shown), 1.0);
    panel.hide(shown);
    let hidden = shown + Duration::from_millis(140);
    assert!(panel.is_animating(hidden - MS));
    assert!(!panel.is_animating(hidden));
    assert_eq!(panel.progress(hidden), 0.0);
}

#[test]
fn a_reveal_turns_around_from_where_it_was() {
    let start = Instant::now();
    let mut panel = Reveal::new(Motion::FULL, Token::Panel, false).delay(token::STAGGER);
    panel.show(start);
    assert_eq!(
        panel.progress(start + token::STAGGER),
        0.0,
        "it waits for its turn"
    );
    let turn = start + token::STAGGER + Duration::from_millis(40);
    let reached = panel.progress(turn);
    assert!(reached > 0.3, "{reached}");
    panel.hide(turn);
    let after = panel.progress(turn + MS);
    assert!((after - reached).abs() < 0.05, "{reached} → {after}");
}

#[test]
fn stagger_spaces_items() {
    assert_eq!(Motion::FULL.stagger(0), Duration::ZERO);
    assert_eq!(Motion::FULL.stagger(4), Duration::from_millis(120));
    assert_eq!(
        Motion::FULL.stagger_by(token::STAGGER_MENU, 2),
        Duration::from_millis(30)
    );
    assert_eq!(Motion::OFF.stagger(4), Duration::ZERO);
}
