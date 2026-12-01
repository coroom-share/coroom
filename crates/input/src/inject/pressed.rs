use super::*;

#[derive(Debug, Default)]
pub struct PressedKeys {
    keys: BTreeMap<u16, BTreeSet<GuestId>>,
    buttons: BTreeMap<MouseButton, BTreeSet<GuestId>>,
}

pub(super) fn edge<K: Ord + Copy>(
    map: &mut BTreeMap<K, BTreeSet<GuestId>>,
    key: K,
    guest: GuestId,
    pressed: bool,
) -> bool {
    if pressed {
        let holders = map.entry(key).or_default();
        let first = holders.is_empty();
        holders.insert(guest);
        first
    } else {
        let Some(holders) = map.get_mut(&key) else {
            return false;
        };
        if !holders.remove(&guest) {
            return false;
        }
        let last = holders.is_empty();
        if last {
            map.remove(&key);
        }
        last
    }
}

impl PressedKeys {
    pub fn key(&mut self, guest: GuestId, code: u16, pressed: bool) -> bool {
        edge(&mut self.keys, code, guest, pressed)
    }

    pub fn is_held(&self, code: u16) -> bool {
        self.keys.contains_key(&code)
    }

    pub fn button(&mut self, guest: GuestId, button: MouseButton, pressed: bool) -> bool {
        edge(&mut self.buttons, button, guest, pressed)
    }

    pub fn release_guest(&mut self, guest: GuestId) -> (Vec<u16>, Vec<MouseButton>) {
        let keys: Vec<u16> = self
            .keys
            .iter()
            .filter(|(_, holders)| holders.contains(&guest))
            .map(|(code, _)| *code)
            .collect();
        let buttons: Vec<MouseButton> = self
            .buttons
            .iter()
            .filter(|(_, holders)| holders.contains(&guest))
            .map(|(button, _)| *button)
            .collect();
        (
            keys.into_iter()
                .filter(|code| self.key(guest, *code, false))
                .collect(),
            buttons
                .into_iter()
                .filter(|button| self.button(guest, *button, false))
                .collect(),
        )
    }
}
