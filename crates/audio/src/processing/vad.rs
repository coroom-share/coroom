use super::{
    DIGITAL_SILENCE_DBFS, VAD_ATTACK_FRAMES, VAD_FLOOR_WINDOW, VAD_HANGOVER_FRAMES,
    VAD_MAX_FLOOR_DBFS, VAD_MIN_DBFS,
};

#[derive(Debug, Clone)]
pub struct Vad {
    levels: [f32; VAD_FLOOR_WINDOW],
    len: usize,
    pos: usize,
    floor_db: f32,
    speaking: bool,
    above: u32,
    hang: u32,
}

impl Default for Vad {
    fn default() -> Self {
        Self::new()
    }
}

impl Vad {
    pub fn new() -> Self {
        Self {
            levels: [0.0; VAD_FLOOR_WINDOW],
            len: 0,
            pos: 0,
            floor_db: -90.0,
            speaking: false,
            above: 0,
            hang: 0,
        }
    }

    pub fn speaking(&self) -> bool {
        self.speaking
    }

    pub fn floor_dbfs(&self) -> f32 {
        self.floor_db
    }

    pub fn update(&mut self, level_dbfs: f32) -> bool {
        let level = level_dbfs.max(-120.0);
        if level > DIGITAL_SILENCE_DBFS {
            self.levels[self.pos] = level;
            self.pos = (self.pos + 1) % VAD_FLOOR_WINDOW;
            self.len = (self.len + 1).min(VAD_FLOOR_WINDOW);
        }
        if self.len > 0 {
            self.floor_db = self.levels[..self.len]
                .iter()
                .copied()
                .fold(f32::INFINITY, f32::min)
                .clamp(-90.0, VAD_MAX_FLOOR_DBFS);
        }
        let on = (self.floor_db + 10.0).max(VAD_MIN_DBFS);
        let off = (self.floor_db + 6.0).max(VAD_MIN_DBFS - 5.0);
        if level > on {
            self.above += 1;
            if self.above >= VAD_ATTACK_FRAMES {
                self.speaking = true;
            }
            if self.speaking {
                self.hang = VAD_HANGOVER_FRAMES;
            }
        } else {
            self.above = 0;
            if self.speaking {
                if level > off {
                    self.hang = VAD_HANGOVER_FRAMES;
                } else {
                    self.hang = self.hang.saturating_sub(1);
                    if self.hang == 0 {
                        self.speaking = false;
                    }
                }
            }
        }
        self.speaking
    }
}
