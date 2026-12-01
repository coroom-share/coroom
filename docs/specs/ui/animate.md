# coroom-ui: animate, animate::animated, animate::animated::state, animate::button, animate::shift, animate::collapse, animate::switch, animate::segments, animate::tone_fade, animate::count, animate::shake

## animate

Components with motion: a button's state changes with a short transition and what enters or
leaves slides. As in osu!, motion follows the hand and never waits for it: the click counts at the
same instant, the transition only changes how it looks. Everything is a function of time (the
`RedrawRequested` timestamp of each frame) and respects `Theme::motion`; while something moves the
next frame is requested (`Shell::request_redraw`) and the window draws at the compositor's pace.
Each widget stores the `Motion` of its last draw in a `Cell` (it can change without the state
changing) and uses it on the next update.

Public items (paths `coroom_ui::animate::*`): `Animated`, `AnimatedButton`, `button`, `Collapse`,
`Count`, `Segments`, `Shake`, `Shift`, `Switch`, `ToneFade`. Wrappers delegate tree, size, layout,
operate, mouse interaction and overlay to their content through the private `delegate!` macro.

## animate::animated

`Animated`: wraps an `iced` button and follows its status (active, hovered, pressed, disabled).
On change, the style catalogue blends the previous and new status (`crate::style::Blend`): colour
on hover (`Token::Hover`), sinking on press (`Token::Press`) and returning (`Token::Quick`).

- `new(content, enabled)`: `content` is a button; `enabled` if it has an action (without one it
  looks disabled). Default cue `Cue::Press`.
- `press_scale(bool)`: shrink to 96 % when pressed (icon buttons only; text is never scaled since
  it would change glyph rasterization every frame).
- `lift(bool)`: rise 1 px on hover (`ButtonClass::lifts`); a whole pixel (text stays sharp),
  rounding at mid-transition; disabled when motion is off. Lift takes precedence over press scale.
- `cue(Option<Cue>)`: sound when pressed (`None`: someone else plays it, like tabs on change).
- Events: left press or finger press over it marks it held and plays the cue if enabled; release
  or finger lift/lost clears it. Going from active to hovered plays `Cue::Hover { x }` with `x` the
  cursor position across the viewport (0..1, 0.5 for an empty viewport).

## animate::animated::state

Button transition state: current and previous status, `since` (when it changed; `None`: always
this way, no transition), `now` (last frame timestamp), `held` (left button pressed over it and
not released), `motion` (from the last draw).

- Token per transition: to pressed `Press`; from pressed `Quick`; otherwise `Hover`.
- `progress()`: eased progress of the running transition, 1 when none or duration zero.

## animate::button

`AnimatedButton`: an `iced` button that animates (`Animated`): the same settings as `Button`
(`on_press`, `on_press_maybe`, `width`, `height`, `padding`, `class`) and converts to `Element`
already wrapped. Without an action it looks disabled. `class` also sets lift and cue from the
class; defaults come from `ButtonClass::default()`. `press_scale` (icon buttons only), `cue`
(default: the class's `ButtonClass::cue`).

`button(content)`: animated button with `content`.

## animate::shift

`Shift::new(content, offset)`: draws its content `offset` away from its place (which does not
change: it does not move others). Used for panels, toasts and rows entering or leaving. The
pointer is translated with it so what is seen is what is pressed; overlays get the offset added
to their translation.

## animate::collapse

`Collapse::new(content, factor)`: content with its height multiplied by `factor` (clamped 0..1)
and clipped: what opens grows and what leaves folds, and what is below slides with it instead of
jumping. At 1 it takes its full height; at 0 it takes nothing and receives no events. The height
is rounded. Outside the visible part nothing is pressable (the cursor levitates). Overlays of the
content (a picker's menu) are forwarded while factor > 0: without this a picker inside a
collapsible did not open.

## animate::switch

`Switch::new(value, on_toggle, size)`: switch `size` tall and twice as wide whose thumb travels
with a spring (`Token::Panel`), stretching with its velocity, and whose rail changes colour with
it. Like `iced`'s: toggles on press (publishes `on_toggle(!value)`, captures the event, plays
`Cue::Toggle`), and without `on_toggle` it looks disabled. Pointer cursor only when enabled.

- Rail: background, border colour and border width (the one of a disabled switch) mixed between
  off and on styles by position.
- Thumb stretch: velocity (travels per second) x 0.04, at most 0.35 (35 % wider), without leaving
  the rail.

## animate::segments

`Segments::new(content, selected, thumb)`: a row of segments (tabs, pickers) with the selected
background below, sliding with a spring (`Token::Panel`) to the new one when the selection
changes; with different widths it also changes width on the way. Segments do not paint their own
selected background. Moving from one to another slides and plays `Cue::Navigate`; with no previous
selection it appears in place.

- `stops(indices)`: only some children are segments (their indices, in order); the others (a gap
  between two groups, a footer) do not count and `selected` is the position among segments. The
  background travels over whatever is between them (the rail).
- State spring position is in segments (1.5: halfway between the second and third).
- `thumb_bounds(segments, position)`: interpolated rectangle at `position`, clamped to the row;
  `None` with no segments.

## animate::tone_fade

`ToneFade::new(content, tone)`: content (a badge or status dot) whose tone colours fade from the
previous tone to the new one (`Token::Panel`) on change: a friend connecting, link quality
dropping. The first tone does not fade. Mid-fade it continues from the tone that was mostly
visible (progress < 0.5 keeps the old origin). Drawn through `crate::style::Fade`.

## animate::count

`Count::new(value, build)`: a figure that counts to its new value in 300 ms (`COUNT`, scaled by the
factor, `Token::Panel` curve) instead of jumping (latencies, the server indicator). `build` draws
the figure for a value; it is called every frame of the count with the intermediate value and must
always produce the same shape (a fixed-width slot, like `crate::widget::figure`), so the row does
not move. Jumps with reduced motion or none. A new value counts from the one currently shown; when
finished, a last layout leaves the exact value.

## animate::shake

`Shake::new(content, error)`: content that shakes side to side (240 ms) when an error appears or
changes to another (`error`: an identifier, like a hash of the text). Without motion (reduced or
off) it does not shake. An error already present when the field appears does not shake it. Plays
`Cue::Error`.

- `shake_offset(t)`: horizontal offset at `t` (0..1) of the duration: three oscillations
  (`SHAKE_CYCLES`) of `SHAKE_DISTANCE` = 4 px dying out as `1 - t^2`, rounded to whole pixels
  (text does not blur between pixels); 0 outside `[0, 1)`.
