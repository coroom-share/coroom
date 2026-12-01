use std::time::Duration;

use coroom_ui::motion::{Instant, Motion, Token};
use coroom_ui::tokens::motion as token;

const MS: Duration = Duration::from_millis(1);

#[test]
fn the_spring_settles_on_time() {
    let start = Instant::now();
    let mut spring = Motion::FULL.spring(Token::Panel, 0.0);
    assert!(!spring.is_animating(start));
    spring.go(1.0, start);
    assert_eq!(spring.value(start), 0.0);
    let settle = token::PANEL;
    let mut previous = 0.0;
    for step in 1..200 {
        let at = start + MS * step;
        let value = spring.value(at);
        assert!(value >= previous && value <= 1.0, "no bounce: {value}");
        previous = value;
    }
    assert!(spring.is_animating(start + settle - MS));
    assert!((1.0 - spring.value(start + settle - MS)).abs() < 0.002);
    assert!(!spring.is_animating(start + settle));
    assert_eq!(spring.value(start + settle), 1.0);
    assert_eq!(spring.velocity(start + settle), 0.0);

    for motion in [Motion::REDUCED, Motion::OFF] {
        let mut jump = motion.spring(Token::Panel, 0.0);
        jump.go(1.0, start);
        assert!(!jump.is_animating(start));
        assert_eq!(jump.value(start), 1.0);
    }
}

#[test]
fn the_spring_does_not_depend_on_the_frame_rate() {
    let start = Instant::now();
    let turn = Duration::from_millis(70);
    let run = |every: u32| {
        let mut spring = Motion::FULL.spring(Token::Panel, 0.0);
        spring.go(1.0, start);
        let mut turned = false;
        let mut out = Vec::new();
        for elapsed in (0..300).step_by(every as usize) {
            let elapsed = MS * elapsed;
            if !turned && elapsed >= turn {
                assert!(spring.velocity(start + turn) > 0.0, "it was heading to 1");
                spring.go(-1.0, start + turn);
                turned = true;
            }
            out.push((elapsed, spring.value(start + elapsed)));
        }
        out
    };
    let fine = run(1);
    for every in [7, 16, 33] {
        for (elapsed, value) in run(every) {
            let index = elapsed.as_millis() as usize;
            assert_eq!(value, fine[index].1, "every {every} ms, at {elapsed:?}");
        }
    }
    assert_eq!(fine.last().map(|sample| sample.1), Some(-1.0), "settled");
}
