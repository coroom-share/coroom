# coroom-input: touch

## touch

Phone touch → host mouse (the Android guest).

`TouchMapper` receives the `MotionEvent`s of the video view as Android gives them (the action, the
pointers with their id and position in view pixels, and `getEventTime()` in ms) and returns the
`InputEvent`s that go to the host. It never reads the clock: time is that of the events, so tests are
deterministic. What is decided without another event (holding a finger still) is decided by
`TouchMapper::tick`, which the app calls when `TouchMapper::next_deadline` arrives (with
`Handler.postAtTime`, which uses the same clock as `getEventTime()`); if it is not called, it is
decided anyway, late, with the next event. Thresholds are the system's (`TouchConfig`, from
`ViewConfiguration`), not our own.

- **Trackpad** (`TouchMode::Trackpad`, default): one finger moves the cursor relatively
  (`InputEvent::MouseMove`), with view pixels converted to host pixels (what the video measures on
  screen) and multiplied by the sensitivity. It does not move until it passes `touch_slop`, and then
  everything travelled since it touched down goes out; pixel remainders are kept. A tap is a left
  click; a two-finger tap, a right click; a two-finger drag, the wheel (in 1/120 of a notch, at
  `WHEEL_PIXELS_PER_NOTCH` host pixels per notch like the desktop touchpad; content follows the
  fingers, as on the phone: moving them down scrolls up, to the right scrolls left). Tapping and,
  before `double_tap_timeout`, touching down again and dragging (or holding still `tap_timeout`)
  drags with the left button held until lifted.
- **Direct** (`TouchMode::Direct`): the cursor goes where the finger is
  (`InputEvent::MouseMoveAbsolute`, minus the black bars as in desktop mode, `VideoRect`; outside the
  video, to the edge). A tap is a left click; a drag, a drag with the left button; holding still
  `long_press_timeout`, a right click (and afterwards it only moves the cursor). The left button is
  pressed when the gesture is decided (on passing `touch_slop` or on lifting), not on touching down:
  otherwise every long press would make a left click before the right one. Two fingers as in the
  trackpad.

Three or more fingers, and what remains of a two-finger gesture after lifting one, do nothing until
all are lifted. `ACTION_CANCEL` (the system takes the gesture) releases what is held without
clicking. Pointers are tracked by id (`getPointerId`), not by index, which changes when another finger
lifts.

### Items

- `motion_event`: the `android.view.MotionEvent` constants `TouchAction::from_android` understands:
  `ACTION_DOWN` (first finger), `ACTION_UP` (last finger), `ACTION_MOVE`, `ACTION_CANCEL`,
  `ACTION_POINTER_DOWN` (one more finger), `ACTION_POINTER_UP` (a finger lifts and others remain).
- `TouchConfig { touch_slop, tap_timeout_ms, long_press_timeout_ms, double_tap_timeout_ms,
  sensitivity }`: gesture thresholds, those of `android.view.ViewConfiguration` of the device
  (already scaled to its density), passed by the app. `touch_slop` (`getScaledTouchSlop()`): how far a
  finger may move (view pixels) and still be a tap. `tap_timeout_ms` (`getTapTimeout()`): in the
  trackpad, how long the second tap's finger must stay still to drag with the left button without
  moving. `long_press_timeout_ms` (`getLongPressTimeout()`): a longer touch is not a click; in direct
  mode it is the right click. `double_tap_timeout_ms` (`getDoubleTapTimeout()`): from lifting a tap,
  the time to touch down again and drag with the left button (trackpad). `sensitivity`: trackpad
  multiplier of cursor motion (1 = the finger travels as much as the cursor over the video).
  `new(...)` takes the `ViewConfiguration` values with sensitivity 1.
- `TouchMode::{Trackpad (default, relative cursor), Direct (cursor under the finger)}`.
- `TouchPointer { id, x, y }`: one finger of a `MotionEvent`: `getPointerId(i)` (stable while it is
  down), `getX(i)` and `getY(i)` (view pixels).
- `TouchAction`: what happened (`getActionMasked()`, and the finger of `getActionIndex()` when it is
  only one): `Down` (first finger), `PointerDown(id)` (another finger), `Move`, `PointerUp(id)` (a
  finger lifts and others remain), `Up` (the last lifts), `Cancel` (the system takes the gesture:
  release everything without a click). `from_android(action_masked, action_pointer_id)`; `None` for
  what is not touch (`ACTION_HOVER_*`, `ACTION_SCROLL`…).
- `Finger`: a finger that is down: where it started and where it is.
- `Gesture`: the gesture in progress: `Idle` (no fingers); `Pending` (one undecided finger that has
  not passed `touch_slop`; `after_tap`: down in time after a tap, a trackpad drag with the left
  button); `Moving` (one finger moving the cursor from `last`, with the left button held if `held`);
  `TwoPending` (two undecided fingers; `start` is their midpoint); `Scrolling` (two fingers moving
  the wheel from `last`, their midpoint); `Done` (nothing more until all lift).
- `TouchMapper`: touch → mouse.
  - `new(config)`: trackpad mode, without view or frame yet. `set_config(config)` (valid from the next
    event), `config()`, `mode()`.
  - `set_mode(mode)`: the gesture in progress is abandoned and what is held is released.
  - `set_view(width, height)`: size of the video view, in pixels. `set_host_frame(width, height)`
    (`HostFrameSize`).
  - `set_video_rect(rect)`: where the app draws the video in the view (view pixels) when it is not
    centred and undistorted (with zoom, for example); `None` (or an empty one) goes back to centred.
    `video_rect()`: the video rectangle in the view, if known (the app's or centred in the view).
  - `host_scale()`: host pixels per view pixel (1 without frame or view).
  - `reset()`: releases what is held and abandons the gesture (permission lost, the view no longer
    visible).
  - `next_deadline()`: when (on the `getEventTime()` clock) to call `tick` to decide the gesture in
    progress if no event arrives; `None` when not needed.
  - `tick(time_ms)`: decides what is due at `time_ms` without another event (holding a finger still).
  - `on_touch(action, pointers, time_ms)`: a `MotionEvent`: the action, all its fingers (including
    those lifting) and its time. What expired before this event goes first (in case `tick` was not
    called). A `Down` while a gesture is in progress means the previous `ACTION_UP` was lost: the left
    button is released and another gesture starts; a `PointerDown` without `Down` starts the gesture.
  - Internals: `add` and `update` (known finger positions), `second_finger` (another finger touched
    down; both start here; while dragging with the left button the other finger does not count),
    `advance` (what fingers do when moving; a pinch or rotation is neither click nor wheel), `lift`
    (finger `id` lifts, with its last position), `expire` (what is due with the finger still: second
    tap held still drags with the left button; long press is a right click and the finger then only
    moves the cursor; with two fingers the long press does not run), `abort` (release the left button
    if held and forget the gesture, no click), `press` (press or release the left button if it
    changes), `centroid` (midpoint of the fingers down), `position(pointer)` (the position if it is a
    number: a finger touching down without a valid position starts nothing).

Tests (`touch/tests*.rs`) use sample thresholds (the default `ViewConfiguration` at density 1) and a
960×540 view of a 1920×1080 host (every view pixel is two host pixels).
