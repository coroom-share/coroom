use std::fmt;

use sha2::{Digest, Sha512};

use crate::identity::PUBLIC_KEY_LENGTH;

pub const SAFETY_NUMBER_GROUPS: usize = 12;
pub const SAFETY_NUMBER_GROUP_DIGITS: usize = 5;

pub(crate) const LABEL: &[u8] = b"coroom safety number v1";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SafetyNumber {
    groups: [u32; SAFETY_NUMBER_GROUPS],
}

impl SafetyNumber {
    pub fn between(a: &[u8; PUBLIC_KEY_LENGTH], b: &[u8; PUBLIC_KEY_LENGTH]) -> SafetyNumber {
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        let digest = Sha512::new()
            .chain_update(LABEL)
            .chain_update(low)
            .chain_update(high)
            .finalize();
        let mut groups = [0u32; SAFETY_NUMBER_GROUPS];
        for (group, chunk) in groups.iter_mut().zip(digest.as_chunks::<5>().0) {
            let value = chunk
                .iter()
                .fold(0u64, |acc, &byte| (acc << 8) | u64::from(byte));
            *group = u32::try_from(value % 100_000).unwrap_or(0);
        }
        SafetyNumber { groups }
    }

    pub fn groups(&self) -> [u32; SAFETY_NUMBER_GROUPS] {
        self.groups
    }

    pub fn digits(&self) -> String {
        self.groups
            .iter()
            .map(|group| format!("{group:05}"))
            .collect()
    }
}

impl fmt::Display for SafetyNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, group) in self.groups.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{group:05}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for SafetyNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SafetyNumber({self})")
    }
}
