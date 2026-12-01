use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    pub immersive: char,
    pub release: char,
    pub stats: char,
    pub chat: char,
    pub leave: char,
    pub mic: char,
    pub game: char,
    pub pads: char,
    pub video: char,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            immersive: 'G',
            release: 'R',
            stats: 'S',
            chat: 'C',
            leave: 'Q',
            mic: 'M',
            game: 'V',
            pads: 'J',
            video: 'I',
        }
    }
}

impl Shortcuts {
    pub fn letters(&self) -> [char; 9] {
        [
            self.immersive,
            self.release,
            self.stats,
            self.chat,
            self.leave,
            self.mic,
            self.game,
            self.pads,
            self.video,
        ]
    }

    pub fn letter_mut(&mut self, index: usize) -> &mut char {
        match index {
            0 => &mut self.immersive,
            1 => &mut self.release,
            2 => &mut self.stats,
            3 => &mut self.chat,
            4 => &mut self.leave,
            5 => &mut self.mic,
            6 => &mut self.game,
            7 => &mut self.pads,
            _ => &mut self.video,
        }
    }

    pub fn is_valid(&self) -> bool {
        let letters = self.letters();
        letters.iter().all(char::is_ascii_alphabetic)
            && letters
                .iter()
                .enumerate()
                .all(|(i, a)| letters[i + 1..].iter().all(|b| !a.eq_ignore_ascii_case(b)))
    }

    pub(super) fn free_new(&mut self) {
        for index in [1, 8] {
            let taken = |letter: char, shortcuts: &Self| {
                shortcuts.letters()[..]
                    .iter()
                    .enumerate()
                    .any(|(other, used)| other != index && used.eq_ignore_ascii_case(&letter))
            };
            if !taken(self.letters()[index], self) {
                continue;
            }
            let default = Self::default().letters()[index];
            if let Some(letter) = std::iter::once(default)
                .chain('A'..='Z')
                .find(|letter| !taken(*letter, self))
            {
                *self.letter_mut(index) = letter;
            }
        }
    }
}
