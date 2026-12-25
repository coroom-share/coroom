const ENTRIES: usize = 4096;

const MOST_BITS: u32 = 12;

pub(super) struct Unpacked {
    pub(super) pixels: Vec<u8>,
    before: usize,
    last: [(usize, u32); 2],
}

struct Table {
    prefix: [u16; ENTRIES],
    last: [u8; ENTRIES],
    first: [u8; ENTRIES],
    length: [u16; ENTRIES],
}

pub(super) fn unpack(mut codes: impl Iterator<Item = u8>, count: usize) -> Option<Unpacked> {
    let size = codes.next()?;
    if !(1..=8).contains(&size) {
        return None;
    }
    let clear = 1 << size;
    let end = clear + 1;
    let mut table = Table::new(clear);
    let mut pixels = vec![0; count];
    let (mut bits, mut next) = (u32::from(size) + 1, end + 1);
    let mut previous = None;
    let (mut held, mut waiting) = (0u32, 0);
    let (mut before, mut width, mut read) = (0, bits, 0);
    let mut drawn = 0;
    while drawn < count {
        while waiting < bits {
            held |= u32::from(codes.next()?) << waiting;
            waiting += 8;
        }
        let code = (held & ((1 << bits) - 1)) as usize;
        held >>= bits;
        waiting -= bits;
        (before, width, read) = (read, bits, read + bits as usize);
        if code == clear {
            (bits, next, previous) = (u32::from(size) + 1, end + 1, None);
            continue;
        }
        if code == end || code > next || (previous.is_none() && code > clear) {
            return None;
        }
        if let Some(previous) = previous
            && next < ENTRIES
        {
            table.add(next, previous, code);
            next += 1;
        }
        if next >> bits > 0 && bits < MOST_BITS {
            bits += 1;
        }
        table.draw(code, pixels.get_mut(drawn..)?);
        drawn += usize::from(table.length[code]);
        previous = Some(code);
    }
    let mut last = previous.unwrap_or(clear);
    let room = count + usize::from(table.length[last]) - drawn;
    while usize::from(table.length[last]) > room {
        last = usize::from(table.prefix[last]);
    }
    Some(Unpacked {
        pixels,
        before,
        last: [(last, width), (end, bits)],
    })
}

impl Unpacked {
    pub(super) fn cut(&self, codes: &[u8]) -> Vec<u8> {
        let (whole, mut bits) = (1 + self.before / 8, self.before as u32 % 8);
        let mut cut = codes[..whole].to_vec();
        let kept = codes.get(whole).copied().unwrap_or_default();
        let mut tail = u32::from(kept) & ((1 << bits) - 1);
        for (code, width) in self.last {
            tail |= (code as u32) << bits;
            bits += width;
        }
        cut.extend(&tail.to_le_bytes()[..bits.div_ceil(8) as usize]);
        cut
    }
}

impl Table {
    fn new(colours: usize) -> Self {
        let mut table = Self {
            prefix: [0; ENTRIES],
            last: [0; ENTRIES],
            first: [0; ENTRIES],
            length: [0; ENTRIES],
        };
        for colour in 0..colours {
            table.last[colour] = colour as u8;
            table.first[colour] = colour as u8;
            table.length[colour] = 1;
        }
        table
    }

    fn add(&mut self, entry: usize, previous: usize, code: usize) {
        self.prefix[entry] = previous as u16;
        self.first[entry] = self.first[previous];
        self.length[entry] = self.length[previous] + 1;
        self.last[entry] = self.first[code];
    }

    fn draw(&self, mut code: usize, pixels: &mut [u8]) {
        for at in (0..usize::from(self.length[code])).rev() {
            if let Some(pixel) = pixels.get_mut(at) {
                *pixel = self.last[code];
            }
            code = usize::from(self.prefix[code]);
        }
    }
}

#[cfg(test)]
mod tests;
