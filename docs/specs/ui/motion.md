# coroom-ui: motion, motion::preference, motion::reveal, motion::spring

## motion

Motion: animations are a function of time, never of frames. Everything is evaluated with an
`Instant`: the same instant gives the same value whether drawn at 60, 144 or 240 Hz, and a dropped
frame delays nothing. Built on the animation library that `iced` already ships (`Animation` and
`Easing`, from `lilt`), no new dependencies. Every type answers `is_animating(at)`: while nothing
moves, nothing needs drawing.

- Re-exports: `Animation`, `Easing`, `Float` (from `iced_core::animation`), `Instant` (from
  `iced_core::time`).
- `Token`: the motion tokens of `crate::tokens::motion` with their curve.

| Token | Use | Entry duration | Entry curve |
|---|---|---|---|
| `Hover` | colour and background on hover | 90 ms | linear |
| `Press` | sinking when pressed | 60 ms | ease-out-expo |
| `Quick` | press, switches, badges | 140 ms | ease-out-expo |
| `Panel` | panels, dropdowns, toasts, dialogs | 200 ms | ease-out-expo |
| `Screen` | screen change | 260 ms | ease-out-expo |
| `Moment` | moments (opening the room, entering, handing it over), staggered | 420 ms | ease-out-expo |

- `Token::duration()`: entry duration with no preference applied. `Token::easing()`: entry curve.
- `EXIT_EASING`: the curve of every exit, `Easing::EaseInOut`.

## motion::preference

`Motion`: the system or user motion preference: full or reduced, plus a factor multiplying
durations (KDE `AnimationDurationFactor`; 0 removes animations). Reduced keeps short fades and
removes slides, scales and staggering.

- Constants: reduced-motion fade cap `REDUCED_FADE` = `tokens::motion::QUICK` (fades stay short);
  maximum accepted factor `MAX_FACTOR` = 20 (KDE's goes from 0 to a few).
- `FULL` (default): all animations with their durations. `REDUCED`: short fades, no slides,
  scales or staggering. `OFF`: factor 0, everything changes at once.
- `new(reduced, factor)`: a factor that is not finite and non-negative counts as 1; clamped to 20.
- `is_reduced`, `factor`, `is_off` (factor 0), `with_reduced`, `with_factor`.
- `scale(duration)`: multiplies any duration by the factor (rounded to nanoseconds; factor 1
  returns it unchanged).
- `duration(token)`: entry duration under this preference (reduced: at most a short fade), scaled.
- `exit_duration(token)`: 70 % of the entry (`tokens::motion::EXIT_PERCENT`).
- `enter(token, state)`: an `Animation` from `state` with the entry duration and token curve
  (launch it with `Animation::go`). `exit(token, state)`: exit duration and `EXIT_EASING`.
- `stagger(index)`: delay of list item `index` (`tokens::motion::STAGGER` each).
  `stagger_by(step, index)`: same with another step (`STAGGER_MENU` in dropdowns); zero when
  reduced; index saturates at `u32::MAX`.
- `slide(distance)`: `distance` with full motion, 0 when reduced or off.
- `start_scale(from)`: start scale of something that grows when appearing (like the 0.94 of
  dialogs); 1 when reduced or off. `press_scale()`: `start_scale(PRESS_SCALE)` (0.96 or 1).
- `spring(token, value)`: a spring at rest at `value` that settles within the token duration.
  `spring_settle(token)`: zero when reduced (it is a displacement, so it jumps), else `duration`.

## motion::reveal

`Reveal`: something that appears and disappears. It enters with its token's duration and curve
(plus an optional delay, for staggering) and exits with 70 % and `EXIT_EASING`. It can reverse
halfway and continues from where it was.

- `new(motion, token, shown)`: at rest, visible or hidden. `delay(d)`: entry delay (from
  `Motion::stagger`); the exit does not wait.
- `set_motion` (applies from the next change), `motion`, `is_shown` (heading to or at visible).
- `show(at)`, `hide(at)`, `set(shown, at)`: no-op if already heading there. Implementation order
  matters: first `go_mut` (the start point is computed with the curve that was running), then
  replace duration, curve and delay for the new leg.
- `progress(at)`: 0 hidden to 1 visible with the curve (the opacity).
- `offset(at, distance)`: displacement of something entering from `distance` (0 when reduced).
- `scale(at, from)`: scale of something growing from `from` (1 when reduced).
- `is_animating(at)`: whether another frame is needed.

## motion::spring

`Spring`: critically damped spring (no bounce), closed form in time:
`x(t) = target + (d0 + (v0 + w*d0)*t) * e^(-w*t)`, with `d0` the distance and `v0` the velocity at
launch. Changing target midway keeps position and velocity, so the hand always leads. At the end
of its settle duration it sits exactly on the target.

- `SETTLE` = 9.23: with `w = SETTLE / duration`, less than 0.1 % of the travel remains at the end
  of the duration (`(1 + u) * e^-u = 0.001` for `u ~ 9.23`).
- `new(value, settle)`: at rest at `value`; settle zero jumps to the target.
- `set_settle` (from the next target), `target`.
- `go(target, at)`: head to `target` from the position and velocity at `at` (no-op if unchanged).
- `value(at)`, `velocity(at)` (units per second), `is_animating(at)` (elapsed since launch <
  settle). Outside the animation the state is `(target, 0)`.
