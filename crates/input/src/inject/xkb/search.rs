use super::*;

pub(super) struct Search<'a> {
    pub(super) keymap: &'a xkb::Keymap,
    pub(super) group: &'a Group,
    pub(super) layout: u32,
    pub(super) depressed: xkb::ModMask,
    pub(super) locked: xkb::ModMask,
    pub(super) shift_held: bool,
    pub(super) level3_held: bool,
    pub(super) held: &'a dyn Fn(u16) -> bool,
}

impl Search<'_> {
    pub(super) fn stroke(
        &self,
        sym: u32,
        ch: Option<char>,
        latched: xkb::ModMask,
    ) -> Option<Stroke> {
        let keys = self.group.keys.get(&sym)?;
        let shift = (!self.shift_held).then(|| self.group.shift.first().copied());
        let level3 = (!self.level3_held).then(|| self.group.level3.first().copied());
        let mut options = vec![(None, None)];
        if let Some(Some(shift)) = shift {
            options.push((Some(shift), None));
        }
        if let Some(Some(level3)) = level3 {
            options.push((None, Some(level3)));
            if let Some(Some(shift)) = shift {
                options.push((Some(shift), Some(level3)));
            }
        }
        let mut state = xkb::State::new(self.keymap);
        keys.iter()
            .filter(|key| !(self.held)(**key))
            .flat_map(|&key| {
                options
                    .iter()
                    .map(move |&(shift, level3)| Stroke { key, shift, level3 })
            })
            .filter(|stroke| {
                let mut mask = self.depressed;
                if stroke.shift.is_some() {
                    mask |= self.group.shift_mask;
                }
                if stroke.level3.is_some() {
                    mask |= self.group.level3_mask;
                }
                state.update_mask(mask, latched, self.locked, 0, 0, self.layout);
                let code = xkb::Keycode::new(u32::from(stroke.key) + EVDEV_OFFSET);
                state.key_get_one_sym(code).raw() == sym
                    && ch.is_none_or(|ch| state.key_get_utf32(code) == u32::from(ch))
            })
            .min_by_key(Stroke::rank)
    }
}

pub(super) fn context() -> xkb::Context {
    let mut context = xkb::Context::new(xkb::CONTEXT_NO_ENVIRONMENT_NAMES);
    context.set_log_level(xkb::LogLevel::Error);
    context
}

pub(super) fn host_locale() -> OsString {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .filter_map(std::env::var_os)
        .find(|value| !value.is_empty())
        .unwrap_or_else(|| "C".into())
}

pub(super) fn compose_table(
    context: &xkb::Context,
    compose: Compose<'_>,
) -> Option<compose::Table> {
    let from_locale = |locale: &std::ffi::OsStr| {
        compose::Table::new_from_locale(context, locale, compose::COMPILE_NO_FLAGS)
            .or_else(|()| {
                compose::Table::new_from_locale(context, "C".as_ref(), compose::COMPILE_NO_FLAGS)
            })
            .inspect_err(|()| {
                tracing::debug!(?locale, "no compose table: dead keys are not used for text");
            })
            .ok()
    };
    match compose {
        Compose::Host => from_locale(&host_locale()),
        Compose::Locale(locale) => from_locale(locale.as_ref()),
        Compose::Rules(rules) => compose::Table::new_from_buffer(
            context,
            rules,
            "C",
            compose::FORMAT_TEXT_V1,
            compose::COMPILE_NO_FLAGS,
        )
        .ok(),
        Compose::None => None,
    }
}
