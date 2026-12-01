# coroom-input: keymap

## keymap

Keys: physical `winit` key → **evdev** code (the wire format) → Windows set 1 scancode (`SendInput`
with `KEYEVENTF_SCANCODE`).

Everything comes from one fixed list, `KEYS`, covering a full ANSI and ISO keyboard (with the ISO `<>`
key, `IntlBackslash`), the keypad, the editing and arrow keys with the `E0` prefix, the most common
media keys and the Japanese and Korean keys that have their own scancode. The lookup tables
(`scancode_from_evdev` and `evdev_from_scancode`) are **generated** from it at compile time; tests
check there are no repeated codes, that the round trip is exact and that the list agrees with
`winit`'s on the platform it is built for.

Scancodes: the low byte is the set 1 *make* code and `0xE0` in the high byte marks extended keys
(`KEYEVENTF_EXTENDEDKEY`). Pause is `0x45` (Windows synthesises it like that; the `E1 1D 45` of the
PS/2 wire cannot be sent with `SendInput`) and Num Lock is `0xE045`, as in `winit`.

Android has no `winit`: there the table is another one, from Android `KEYCODE_*` to evdev (`android`),
and only the codes (`evdev`) and `Scancode` remain here.

- `evdev`: evdev codes (`linux/input-event-codes.h`) used outside the table: `KEY_ESC`,
  `KEY_LEFTCTRL`, `KEY_LEFTALT`, `KEY_RIGHTCTRL`, `KEY_RIGHTALT`, the letters `KEY_G`, `KEY_O`,
  `KEY_Q`, `KEY_W`, `KEY_A`, `KEY_S`, `KEY_D`, `KEY_E`, `KEY_R`, `KEY_F`, `KEY_TAB`, `KEY_ENTER`,
  `KEY_SPACE`, `KEY_LEFTSHIFT`, `KEY_RIGHTSHIFT`, `KEY_CAPSLOCK`, `KEY_NUMLOCK`, `KEY_SCROLLLOCK`,
  `KEY_LEFTMETA`, `KEY_RIGHTMETA`, the arrows `KEY_UP`, `KEY_LEFT`, `KEY_RIGHT`, `KEY_DOWN`;
  `KEY_LIMIT` (largest keyboard code of the table plus one); and the mouse buttons `BTN_LEFT`,
  `BTN_RIGHT`, `BTN_MIDDLE`, `BTN_SIDE` (rear side) and `BTN_EXTRA` (front side).
- `Scancode(u16)`: set 1 scancode, low byte the code, `0xE0` in the high byte when extended. `code()`:
  the *make* code without prefix. `extended()`: whether it carries the `E0` prefix
  (`KEYEVENTF_EXTENDEDKEY`).

## keymap::desktop (not on Android)

The table of `winit` keys and the lookups derived from it.

- `KEYS`: the fixed list: `winit` key, evdev code and set 1 scancode.
- `scancode_slot(scancode)`: position of a scancode in the reverse table: `0..256` without prefix,
  `256..512` with `E0`; an unknown prefix is `None` (and a compile-time error for `KEYS`).
- `EVDEV_TO_SCANCODE` (0 = no scancode) and `SCANCODE_TO_EVDEV` (0 = no key), generated from `KEYS`.
- `evdev_from_keycode(code)`: evdev code of a `winit` key, if in the table. `keycode_from_evdev(code)`:
  the reverse.
- `keycode_from_name(name)`: key by name (`--ptt KEY`): a letter (`v`), a digit (`5`) or the `winit`
  name ignoring case (`F12`, `CapsLock`, `Backquote`, `ControlRight`…).
- `evdev_from_physical(key)`: evdev code of a physical key: by the table or, if `winit` did not
  identify it, by the native code (XKB minus 8 on Linux, scancode on Windows).
- `scancode_from_evdev(code)` and `evdev_from_scancode(scancode)`.

Tests (`keymap/desktop/tests.rs`): keys by name, no repeated codes, exact round trip, the 105 keys of
a full ISO keyboard (ANSI is 104, without `IntlBackslash`) and the extended keys of a 105-key keyboard
are covered, and the table agrees with `winit`'s own on this platform (evdev on Linux, scancode on
Windows) for every key `winit` can convert.
