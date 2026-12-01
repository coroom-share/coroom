use super::*;

struct OwnedKeymap(xkb::Keymap);

#[allow(unsafe_code)]
unsafe impl Send for OwnedKeymap {}

impl std::fmt::Debug for OwnedKeymap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keymap")
    }
}

#[derive(Debug)]
pub struct TextKeymap {
    keymap: OwnedKeymap,
    groups: Vec<Group>,
}

impl TextKeymap {
    pub fn from_fd(fd: &OwnedFd, size: u32) -> Result<Self, String> {
        if size == 0 || size > MAX_KEYMAP_BYTES {
            return Err(format!("keyboard keymap of {size} bytes"));
        }
        let file = std::fs::File::from(
            fd.try_clone()
                .map_err(|err| format!("could not duplicate the keymap fd: {err}"))?,
        );
        let mut bytes = vec![0u8; size as usize];
        file.read_exact_at(&mut bytes, 0)
            .map_err(|err| format!("could not read the keyboard keymap: {err}"))?;
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        let text = String::from_utf8(bytes)
            .map_err(|_| "the keyboard keymap is not UTF-8 text".to_owned())?;
        Self::from_string(text, Compose::Host)
    }

    pub fn from_string(text: String, compose: Compose<'_>) -> Result<Self, String> {
        let context = context();
        let keymap = xkb::Keymap::new_from_string(
            &context,
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .ok_or_else(|| "libxkbcommon could not compile the keyboard keymap".to_owned())?;
        Ok(Self::build(&context, keymap, compose))
    }

    pub fn from_names(
        model: &str,
        layout: &str,
        variant: &str,
        options: &str,
        compose: Compose<'_>,
    ) -> Result<Self, String> {
        let context = context();
        let keymap = xkb::Keymap::new_from_names(
            &context,
            "evdev",
            model,
            layout,
            variant,
            Some(options.to_owned()),
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .ok_or_else(|| format!("libxkbcommon could not compile the layout \"{layout}\""))?;
        Ok(Self::build(&context, keymap, compose))
    }

    pub(super) fn build(context: &xkb::Context, keymap: xkb::Keymap, compose: Compose<'_>) -> Self {
        let table = compose_table(context, compose);
        let mut keys = Vec::new();
        keymap.key_for_each(|_, key| keys.push(key));
        let groups = (0..keymap.num_layouts())
            .map(|layout| group(&keymap, &keys, layout, table.as_ref()))
            .collect();
        Self {
            keymap: OwnedKeymap(keymap),
            groups,
        }
    }

    pub fn groups(&self) -> u32 {
        self.groups.len() as u32
    }

    pub fn mod_mask(&self, name: &str) -> xkb::ModMask {
        let index = self.keymap.0.mod_get_index(name);
        if index == xkb::MOD_INVALID {
            0
        } else {
            1 << index
        }
    }

    pub(super) fn group(&self, group: u32) -> Option<&Group> {
        let count = self.groups.len();
        (count > 0).then(|| &self.groups[group as usize % count])
    }

    pub fn lookup(
        &self,
        ch: char,
        state: KeyboardState,
        held: impl Fn(u16) -> bool,
    ) -> Option<Typing> {
        let group = self.group(state.group)?;
        let layout = state.group % self.groups();
        let depressed = group
            .modifiers
            .iter()
            .filter(|(key, _)| held(*key))
            .fold(0, |mask, (_, m)| mask | m);
        let search = Search {
            keymap: &self.keymap.0,
            group,
            layout,
            depressed,
            locked: state.locked,
            shift_held: group.shift.iter().any(|key| held(*key)),
            level3_held: group.level3.iter().any(|key| held(*key)),
            held: &held,
        };
        let keysym = xkb::utf32_to_keysym(u32::from(ch)).raw();
        let direct = UNICODE_KEYSYM | u32::from(ch);
        let typed = [keysym, direct]
            .into_iter()
            .filter(|sym| *sym != 0)
            .filter_map(|sym| search.stroke(sym, Some(ch), state.latched))
            .min_by_key(Stroke::rank)
            .map(Typing::one);
        typed.or_else(|| {
            group
                .composed
                .get(&ch)?
                .iter()
                .filter_map(|&(dead, base)| {
                    let dead = search.stroke(dead, None, state.latched)?;
                    let base_ch = char::from_u32(xkb::keysym_to_utf32(base.into()));
                    let base = search.stroke(base, base_ch, 0)?;
                    Some(Typing::two(dead, base))
                })
                .min_by_key(Typing::rank)
        })
    }
}
