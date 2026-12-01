use super::*;

pub(crate) fn pick_index<'a>(
    choice: &PadChoice,
    mut connected: impl Iterator<Item = (&'a PadKey, PadLooks)>,
) -> Option<usize> {
    match choice {
        PadChoice::Auto => {
            let mut best: Option<(PadLooks, usize)> = None;
            for (index, (_, looks)) in connected.enumerate() {
                if looks != PadLooks::NotAPad && best.is_none_or(|(found, _)| looks <= found) {
                    best = Some((looks, index));
                }
            }
            best.map(|(_, index)| index)
        }
        PadChoice::Pad(key) => connected.position(|(k, _)| k == key),
    }
}

pub fn pick_or_ask<'a>(
    choice: &PadChoice,
    connected: impl Iterator<Item = (&'a PadKey, PadLooks)>,
    current: Option<usize>,
) -> Option<usize> {
    let connected: Vec<(&PadKey, PadLooks)> = connected.collect();
    match choice {
        PadChoice::Pad(key) => connected.iter().position(|(k, _)| *k == key),
        PadChoice::Auto => {
            if let Some(current) = current
                && connected
                    .get(current)
                    .is_some_and(|(_, looks)| *looks == PadLooks::Gamepad)
            {
                return Some(current);
            }
            let mut pads = connected
                .iter()
                .enumerate()
                .filter(|(_, (_, looks))| *looks == PadLooks::Gamepad)
                .map(|(index, _)| index);
            match (pads.next(), pads.next()) {
                (Some(only), None) => Some(only),
                _ => None,
            }
        }
    }
}

pub fn is_xinput_path(path: &[u8]) -> bool {
    path.windows(4)
        .any(|part| part.eq_ignore_ascii_case(b"&IG_"))
}

pub fn report() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        crate::hidwin::report()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}
