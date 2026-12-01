# coroom-input: XKB text typing

## inject::xkb (Linux, feature `linux-portal`)

The XKB keymap the EI keyboard announces and how to type with it a character without a physical key
(`InputEvent::Text`: the ñ, the á or an emoji from the Android on-screen keyboard).

The compositor says in `ei_keyboard.keymap` which layout the virtual keyboard uses: a text XKB keymap
through an fd (`TextKeymap::from_fd`). On arrival it is indexed, per layout (group): which keys give
each keysym at some level, which keys are modifiers (and which mask they set, checked in an
`xkb_state`) and which characters are composed with a **dead key** and another (`dead_acute` + `a` =
"á"): every pair of a dead key of the layout and a character of the layout goes through the compose
table of the host locale (`LC_ALL`, `LC_CTYPE` or `LANG`, else `C`; the same the applications use,
`~/.XCompose` included) and whatever it gives is noted. A new keymap arrives with a new device and is
indexed again.

Every lookup (`TextKeymap::lookup`) runs **against the current keyboard state**: the active layout and
the latched and locked modifiers (`ei_keyboard.modifiers`: Caps Lock, Num Lock…) and those the guests
hold (never released). Among the keys that give the character's keysym (`xkb_utf32_to_keysym`, or its
direct Unicode form `U+XXXX`) and the Shift and AltGr (`ISO_Level3_Shift`) combinations that can be
added, the valid one is the one that in an `xkb_state` with that state gives **exactly** that keysym
and that character (with Control held, for example, none); the one asking to press fewer modifiers
wins and, on a tie, the lowest code, with codes above 255 (which XWayland does not deliver to its
clients) last. If the character has no key, a dead key and another that compose it are searched. With
no way at all, `None`: it cannot be typed.

### Constants

- `MAX_KEYMAP_BYTES` (16 MiB): largest keymap accepted from the compositor (real ones are around
  100 KiB).
- `EVDEV_OFFSET` (8): distance between the XKB keycode and the evdev one.
- `MAX_X11_KEYCODE` (255): the largest X11 keycode; those above (like the `KEY_EURO` of some keymaps)
  do not reach XWayland clients, which is where many games run.
- `UNICODE_KEYSYM` (`0x0100_0000`): direct Unicode form of keysyms (`U+XXXX`).
- `DEAD_KEYSYMS` (`0xfe50..=0xfe93`): keysyms of dead keys (`dead_grave` … `dead_lowline` and the
  following ones).

### Items

- `Compose`: which compose table to use for dead keys: `Host` (that of this process's locale:
  `LC_ALL`, `LC_CTYPE` or `LANG`, else `C`), `Locale(name)` (a given locale), `Rules(text)` (the rules
  of a `Compose` file, for tests) or `None` (only what has a key).
- `KeyboardState { group, latched, locked }`: compositor keyboard state the lookup runs against (from
  `ei_keyboard.modifiers`): active layout from 0, latched modifiers and locked modifiers (Caps Lock,
  Num Lock…).
- `Stroke { key, shift, level3 }`: one stroke: the key (evdev code, EI's) and the modifiers to press
  before it that were not already held (the Shift key and the AltGr key, if needed). Ranked by: keys
  XWayland sees first, then fewer modifiers, then the lowest code. `modifiers()` gives the modifiers
  it presses, in order.
- `Typing`: how to type a character: one stroke or, with a dead key, two in a row. `strokes()` gives
  them in order (each released before the next).
- `Group`: one layout of the keymap: per keysym the keys that give it at some level (preferred first);
  per character the (dead key, keysym) pairs the compose table turns into it; modifier keys (those
  that set some mask when pressed alone) and their mask; the Shift keys and the AltGr keys (preferred
  first) and their masks.
- `OwnedKeymap`: the compiled keymap with a single owner; it is `Send` but not `Sync` (see
  `docs/development/unsafe.md`).
- `TextKeymap`: which key, modifiers and dead key give each character in each layout of an XKB keymap.
  - `from_fd(fd, size)`: reads the keymap from the `ei_keyboard.keymap` fd (`size` bytes, the last may
    be a NUL), with the host compose table. Errors: too large, unreadable, not UTF-8 or not compilable.
  - `from_string(text, compose)`: compiles a keymap in the XKB text format (that of `xkbcomp` and
    Wayland).
  - `from_names(model, layout, variant, options, compose)`: compiles the keymap of an RMLVO (`evdev`
    rules) with the system XKB data, ignoring the `XKB_DEFAULT_*` variables.
  - `groups()`: layouts in the keymap. `mod_mask(name)`: the mask of modifier `name` (`"Lock"`,
    `"Mod2"`…), or 0 if the keymap lacks it.
  - `lookup(ch, state, held)`: how to type `ch` with the keyboard in `state` and the keys `held` says
    guests hold (untouched: the key of the character cannot be one of them and no modifier is
    released), if possible. A group out of range wraps around, as XKB does by default. Latched
    modifiers are consumed by the first stroke.
- `Search`: one lookup: the masks set by the modifiers the guests hold. `stroke(sym, ch, latched)`:
  the best stroke giving `sym` (and `ch` if asked: so a held Control, which changes the character,
  is not valid) with the lookup state and the latched mask. What can be added: nothing, or the key of
  each modifier not yet held.
- `context()`: an XKB context; compiler warnings (unknown keysyms…) are not ours and are silenced.
- `host_locale()`: the locale of this process for composing, chosen like applications do.
- `mask_of(keymap, key, layout)`: the mask `key` sets when pressed alone in `layout`.
- `modifier_keys(keymap, modifiers, layout, wanted, preferred)`: of `modifiers`, the keys whose first level in `layout` is one of `wanted`
  and that set the same mask as the preferred one: those of `wanted` first in their order, and in each
  `preferred` first and the rest by code.
- `group(...)` indexes one layout; `composed(table, keys)`: what the compose table gives with each dead key of the layout followed by each
  character of the layout, checked with an `xkb_compose_state`.

### Tests

`inject/xkb/tests*.rs` with the Spanish (`es`) and Latin American (`latam`) layouts and their own
compose rules: the euro sign comes from `E` with AltGr (not `KEY_EURO`, above 255); with AltGr already
held by a guest it is not pressed again; `+` uses Shift on its key, not the keypad; accented and
diaeresis vowels compose with the layout's dead key (another one in `latam`) and not without a rule;
with Caps Lock the ñ asks for Shift and the Ñ does not, digits do not change; what guests hold is never
released (with Shift held the Ñ needs nothing and the ñ cannot be typed; with Control nothing; the
character key cannot be held); groups out of range wrap. With the system compose files of libX11
installed, the á of the Spanish layout comes from its dead key.
