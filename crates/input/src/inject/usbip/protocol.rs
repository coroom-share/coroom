use super::*;

pub(super) fn be32(data: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

pub(super) fn put_be32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Submit(Submit),
    Unlink { seqnum: u32, target: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submit {
    pub seqnum: u32,
    pub input: bool,
    pub ep: u32,
    pub length: u32,
    pub packets: u32,
    pub setup: [u8; 8],
    pub data: Vec<u8>,
}

pub fn read_command(stream: &mut impl Read) -> std::io::Result<Option<Command>> {
    let mut header = [0u8; HEADER];
    match stream.read_exact(&mut header) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(err),
    }
    match be32(&header, 0) {
        CMD_SUBMIT => {
            let input = be32(&header, 12) == DIR_IN;
            let length = be32(&header, 24);
            let packets = be32(&header, 32);
            let mut data = Vec::new();
            if !input && length > 0 {
                data = vec![0u8; length as usize];
                stream.read_exact(&mut data)?;
            }
            if packets != 0 && packets != u32::MAX {
                let mut skip = vec![0u8; packets as usize * 16];
                stream.read_exact(&mut skip)?;
            }
            Ok(Some(Command::Submit(Submit {
                seqnum: be32(&header, 4),
                input,
                ep: be32(&header, 16),
                length,
                packets,
                setup: header[40..48].try_into().unwrap_or([0; 8]),
                data,
            })))
        }
        CMD_UNLINK => Ok(Some(Command::Unlink {
            seqnum: be32(&header, 4),
            target: be32(&header, 20),
        })),
        other => Err(std::io::Error::new(
            ErrorKind::InvalidData,
            format!("USB/IP: unknown command {other}"),
        )),
    }
}

pub fn ret_submit(seqnum: u32, status: i32, data: &[u8], actual: u32) -> Vec<u8> {
    let mut out = vec![0u8; HEADER + data.len()];
    put_be32(&mut out, 0, RET_SUBMIT);
    put_be32(&mut out, 4, seqnum);
    put_be32(&mut out, 20, status as u32);
    put_be32(&mut out, 24, actual);
    out[HEADER..].copy_from_slice(data);
    out
}

pub fn ret_unlink(seqnum: u32, status: i32) -> Vec<u8> {
    let mut out = vec![0u8; HEADER];
    put_be32(&mut out, 0, RET_UNLINK);
    put_be32(&mut out, 4, seqnum);
    put_be32(&mut out, 20, status as u32);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Data(Vec<u8>),
    Ack,
    Stall,
}
