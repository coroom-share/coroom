use super::*;

pub(super) fn evdev_code(key: xkb::Keycode) -> Option<u16> {
    key.raw()
        .checked_sub(EVDEV_OFFSET)
        .and_then(|code| u16::try_from(code).ok())
}

pub(super) fn mask_of(keymap: &xkb::Keymap, key: xkb::Keycode, layout: u32) -> xkb::ModMask {
    let mut state = xkb::State::new(keymap);
    state.update_mask(0, 0, 0, 0, 0, layout);
    state.update_key(key, xkb::KeyDirection::Down);
    state.serialize_mods(xkb::STATE_MODS_DEPRESSED)
}

pub(super) fn modifier_keys(
    keymap: &xkb::Keymap,
    modifiers: &[(u16, xkb::ModMask)],
    layout: u32,
    wanted: &[u32],
    preferred: u16,
) -> (Vec<u16>, xkb::ModMask) {
    let mut found: Vec<(usize, bool, u16, xkb::ModMask)> = modifiers
        .iter()
        .filter_map(|&(code, mask)| {
            let key = xkb::Keycode::new(u32::from(code) + EVDEV_OFFSET);
            let [sym] = keymap.key_get_syms_by_level(key, layout, 0) else {
                return None;
            };
            let rank = wanted.iter().position(|w| *w == sym.raw())?;
            Some((rank, code != preferred, code, mask))
        })
        .collect();
    found.sort_unstable();
    let mask = found.first().map_or(0, |(_, _, _, mask)| *mask);
    let codes = found
        .into_iter()
        .filter(|(_, _, _, m)| *m == mask)
        .map(|(_, _, code, _)| code)
        .collect();
    (codes, mask)
}

pub(super) fn group(
    keymap: &xkb::Keymap,
    keys: &[xkb::Keycode],
    layout: u32,
    table: Option<&compose::Table>,
) -> Group {
    let modifiers: Vec<(u16, xkb::ModMask)> = keys
        .iter()
        .filter_map(|&key| {
            let code = evdev_code(key)?;
            let mask = mask_of(keymap, key, layout);
            (mask != 0).then_some((code, mask))
        })
        .collect();
    let (shift, shift_mask) = modifier_keys(
        keymap,
        &modifiers,
        layout,
        &[xkb::keysyms::KEY_Shift_L, xkb::keysyms::KEY_Shift_R],
        codes::KEY_LEFTSHIFT,
    );
    let (level3, level3_mask) = modifier_keys(
        keymap,
        &modifiers,
        layout,
        &[xkb::keysyms::KEY_ISO_Level3_Shift],
        codes::KEY_RIGHTALT,
    );
    let mut by_sym: HashMap<u32, Vec<u16>> = HashMap::new();
    for &key in keys {
        let Some(code) = evdev_code(key) else {
            continue;
        };
        if modifiers.iter().any(|(m, _)| *m == code) {
            continue;
        }
        for level in 0..keymap.num_levels_for_key(key, layout) {
            if let [sym] = keymap.key_get_syms_by_level(key, layout, level) {
                let codes = by_sym.entry(sym.raw()).or_default();
                if !codes.contains(&code) {
                    codes.push(code);
                }
            }
        }
    }
    for codes in by_sym.values_mut() {
        codes.sort_unstable_by_key(|code| {
            (u32::from(*code) + EVDEV_OFFSET > MAX_X11_KEYCODE, *code)
        });
    }
    let composed = table
        .map(|table| composed(table, &by_sym))
        .unwrap_or_default();
    Group {
        keys: by_sym,
        composed,
        modifiers,
        shift,
        shift_mask,
        level3,
        level3_mask,
    }
}

pub(super) fn composed(
    table: &compose::Table,
    keys: &HashMap<u32, Vec<u16>>,
) -> HashMap<char, Vec<(u32, u32)>> {
    let dead: BTreeSet<u32> = keys
        .keys()
        .copied()
        .filter(|sym| DEAD_KEYSYMS.contains(sym))
        .collect();
    let bases: BTreeSet<u32> = keys
        .keys()
        .copied()
        .filter(|sym| !DEAD_KEYSYMS.contains(sym) && xkb::keysym_to_utf32((*sym).into()) != 0)
        .collect();
    let mut state = compose::State::new(table, compose::STATE_NO_FLAGS);
    let mut out: HashMap<char, Vec<(u32, u32)>> = HashMap::new();
    for &dead in &dead {
        for &base in &bases {
            state.reset();
            state.feed(dead.into());
            state.feed(base.into());
            if state.status() != compose::Status::Composed {
                continue;
            }
            let Some(text) = state.utf8() else {
                continue;
            };
            let mut chars = text.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                out.entry(ch).or_default().push((dead, base));
            }
        }
    }
    out
}
