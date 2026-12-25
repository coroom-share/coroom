use super::files::segment;

pub fn hidden_frame() -> Vec<u8> {
    let size = [8, 0, 24, 0, 40];
    let components = |count| {
        (1..=count)
            .flat_map(|id| [id, 0x11, 0])
            .collect::<Vec<u8>>()
    };
    let codes = |table: u8| [&[table, 0, 2, 1][..], &[0; 13], &[0, 1, 2]].concat();
    [
        vec![0xff, 0xd8],
        segment(0xe0, b"JFIF"),
        segment(0xc0, &[&size[..], &[3], &components(3)].concat()),
        segment(0xdb, &[&[0][..], &[1; 64]].concat()),
        segment(0xc4, &codes(0x00)),
        segment(0xc4, &codes(0x10)),
        segment(0xee, b"Adobe\0\x64\0\0\0\0\x02"),
        segment(0xc2, &[&size[..], &[2], &components(2)].concat()),
        segment(0xda, &[2, 1, 0, 2, 0, 0, 0, 0]),
        vec![0x11, 0x24, 0x40, 0xff, 0xd9],
    ]
    .concat()
}

pub struct OddJpegs(u64);

impl OddJpegs {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16) % most
    }

    fn byte(&mut self) -> u8 {
        self.below(256) as u8
    }

    fn pick(&mut self, from: &[u8]) -> u8 {
        from[self.below(from.len() as u64) as usize]
    }

    pub fn next(&mut self) -> Vec<u8> {
        let mut file = vec![0xff, 0xd8];
        for table in 0..2 {
            let values = (0..64).map(|_| self.byte() | 1);
            let body: Vec<u8> = std::iter::once(table).chain(values).collect();
            file.extend(segment(0xdb, &body));
        }
        for table in [0x00, 0x01, 0x10, 0x11] {
            file.extend(segment(0xc4, &self.codes(table)));
        }
        if self.below(2) == 0 {
            file.extend(segment(0xdd, &[0, self.pick(&[0, 1, 2, 3, 7, 50])]));
        }
        let mut frame = vec![8, 0, self.byte() % 80 + 1, 0, self.byte() % 80 + 1, 3];
        for component in 1..=3 {
            let sampling = self.pick(&[1, 1, 2, 4]) << 4 | self.pick(&[1, 1, 2, 3, 4]);
            frame.extend([component, sampling, self.byte() % 2]);
        }
        file.extend(segment(0xc0, &frame));
        for _ in 0..self.pick(&[1, 1, 2, 3, 4, 8]) {
            let (count, first) = (self.pick(&[1, 2, 3, 3]), self.byte() % 3);
            let mut scan = vec![count];
            for at in 0..count {
                scan.extend([1 + (first + at) % 3, self.pick(&[0, 1, 0x10, 0x11])]);
            }
            scan.extend([0, 63, 0]);
            file.extend(segment(0xda, &scan));
            for at in 0..self.below(300) {
                match self.below(30) {
                    0 => file.extend([0xff, 0xd0 + (at % 8) as u8]),
                    1..=10 => file.push(0),
                    _ => file.push(self.byte() & 0x7f),
                }
            }
        }
        file.extend([0xff, 0xd9]);
        file
    }

    fn codes(&mut self, table: u8) -> Vec<u8> {
        let most = if table < 0x10 { 12 } else { 160 };
        let (mut free, mut total) = (1u32, 0u32);
        let mut counts = [0u8; 16];
        for count in &mut counts {
            free = (free * 2).min(1000);
            let room = (free - 1).min(20).min(most - total);
            *count = self.below(u64::from(room) + 1) as u8;
            free -= u32::from(*count);
            total += u32::from(*count);
        }
        let mut body = vec![table];
        body.extend(counts);
        let category = if table < 0x10 { 16 } else { 256 };
        body.extend((0..total).map(|_| self.below(category) as u8));
        body
    }
}
