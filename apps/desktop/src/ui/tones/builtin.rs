use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Builtin {
    Chime,
    Rise,
    Fall,
    Bells,
    Knock,
    Arpeggio,
    Chord,
    Bubble,
    Ping,
}

impl Builtin {
    pub const ALL: [Builtin; 9] = [
        Builtin::Chime,
        Builtin::Rise,
        Builtin::Fall,
        Builtin::Bells,
        Builtin::Knock,
        Builtin::Arpeggio,
        Builtin::Chord,
        Builtin::Bubble,
        Builtin::Ping,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Builtin::Chime => "chime",
            Builtin::Rise => "rise",
            Builtin::Fall => "fall",
            Builtin::Bells => "bells",
            Builtin::Knock => "knock",
            Builtin::Arpeggio => "arpeggio",
            Builtin::Chord => "chord",
            Builtin::Bubble => "bubble",
            Builtin::Ping => "ping",
        }
    }

    pub fn from_key(key: &str) -> Option<Builtin> {
        Builtin::ALL.into_iter().find(|tone| tone.key() == key)
    }

    pub fn samples(self) -> Vec<f32> {
        let raw = render(&self.voices());
        normalize(raw)
    }

    pub fn wav(self) -> Vec<u8> {
        wav_pcm16(RATE, 1, &to_i16(&self.samples(), 1.0))
    }

    fn voices(self) -> Vec<Voice> {
        match self {
            Builtin::Chime => vec![
                Voice::new(0.0, 783.99, 0.09, &CHIME)
                    .decay(0.045)
                    .attack(0.004),
                Voice::new(0.09, 1046.50, 0.09, &CHIME)
                    .decay(0.045)
                    .attack(0.004),
            ],
            Builtin::Rise => vec![
                Voice::new(0.0, 659.25, 0.30, &BELL).decay(0.12),
                Voice::new(0.12, 987.77, 0.30, &BELL).decay(0.16),
            ],
            Builtin::Fall => vec![
                Voice::new(0.0, 880.00, 0.30, &BELL).decay(0.11),
                Voice::new(0.13, 587.33, 0.32, &BELL).decay(0.17).gain(0.85),
            ],
            Builtin::Bells => vec![
                Voice::new(0.0, 880.00, 0.34, &BELL).decay(0.14),
                Voice::new(0.11, 1108.73, 0.34, &BELL).decay(0.14),
                Voice::new(0.22, 1318.51, 0.36, &BELL).decay(0.17),
            ],
            Builtin::Knock => vec![
                Voice::new(0.0, 622.25, 0.14, &MARIMBA)
                    .decay(0.05)
                    .attack(0.002)
                    .glide(0.96, 0.03),
                Voice::new(0.15, 622.25, 0.17, &MARIMBA)
                    .decay(0.06)
                    .attack(0.002)
                    .glide(0.96, 0.03)
                    .gain(1.15),
            ],
            Builtin::Arpeggio => vec![
                Voice::new(0.0, 523.25, 0.16, &MARIMBA).decay(0.07),
                Voice::new(0.065, 659.25, 0.16, &MARIMBA).decay(0.07),
                Voice::new(0.13, 783.99, 0.16, &MARIMBA).decay(0.07),
                Voice::new(0.195, 1046.50, 0.30, &MARIMBA).decay(0.12),
            ],
            Builtin::Chord => vec![
                Voice::new(0.0, 392.00, 0.52, &WARM)
                    .decay(0.28)
                    .attack(0.025),
                Voice::new(0.025, 493.88, 0.50, &WARM)
                    .decay(0.28)
                    .attack(0.025),
                Voice::new(0.05, 587.33, 0.48, &WARM)
                    .decay(0.28)
                    .attack(0.025),
                Voice::new(0.075, 783.99, 0.46, &WARM)
                    .decay(0.26)
                    .attack(0.025)
                    .gain(0.8),
            ],
            Builtin::Bubble => vec![
                Voice::new(0.0, 500.0, 0.09, &PURE)
                    .decay(0.05)
                    .attack(0.006)
                    .glide(2.0, 0.06),
                Voice::new(0.11, 600.0, 0.11, &PURE)
                    .decay(0.06)
                    .attack(0.006)
                    .glide(2.0, 0.07),
            ],
            Builtin::Ping => vec![Voice::new(0.0, 1318.51, 0.32, &BELL).decay(0.13)],
        }
    }
}
