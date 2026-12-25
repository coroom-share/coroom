use std::io::{self, ErrorKind, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WhenFull {
    Stop,
    Count,
}

pub(super) struct Sink {
    pub(super) bytes: Vec<u8>,
    pub(super) offered: usize,
    most: usize,
    when_full: WhenFull,
}

impl Sink {
    pub(super) fn new(most: usize, when_full: WhenFull) -> Self {
        Self {
            bytes: Vec::new(),
            offered: 0,
            most,
            when_full,
        }
    }

    pub(super) fn is_full(&self) -> bool {
        self.offered > self.most
    }
}

impl Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.offered += data.len();
        if !self.is_full() {
            self.bytes.extend_from_slice(data);
        } else if self.when_full == WhenFull::Stop {
            return Err(ErrorKind::FileTooLarge.into());
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
