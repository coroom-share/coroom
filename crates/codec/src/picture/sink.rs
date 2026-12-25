use std::io::{self, ErrorKind, Write};

pub(super) struct Sink {
    pub(super) bytes: Vec<u8>,
    pub(super) full: bool,
    most: usize,
}

impl Sink {
    pub(super) fn new(most: usize) -> Self {
        Self {
            bytes: Vec::new(),
            full: false,
            most,
        }
    }
}

impl Write for Sink {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.bytes.len() + data.len() > self.most {
            self.full = true;
            return Err(ErrorKind::FileTooLarge.into());
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
