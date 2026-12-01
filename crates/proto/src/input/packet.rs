use serde::{Deserialize, Serialize};

use super::error::{decode, encode, postcard_error};
use super::pad::check_pads;
use super::{InputEvent, InputState, InputWireError, MAX_EVENTS, PadData};

pub const MAX_PACKET_BYTES: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputPacket {
    pub seq: u32,
    pub sent_us: u32,
    pub queued_us: u16,
    pub events: Vec<InputEvent>,
    pub edge_seq: u16,
    pub state: InputState,
    pub pads: Vec<PadData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputMessage {
    pub seq: u32,
    pub pads: Vec<PadData>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct InputPacketRef<'a> {
    pub seq: u32,
    pub sent_us: u32,
    pub queued_us: u16,
    pub events: &'a [InputEvent],
    pub edge_seq: u16,
    pub state: &'a InputState,
    pub pads: &'a [PadData],
}

fn check_packet(
    events: &[InputEvent],
    state: &InputState,
    pads: &[PadData],
) -> Result<(), InputWireError> {
    if events.len() > MAX_EVENTS {
        return Err(InputWireError::TooManyEvents(events.len()));
    }
    state.check()?;
    check_pads(pads)
}

impl InputPacket {
    fn check(&self) -> Result<(), InputWireError> {
        check_packet(&self.events, &self.state, &self.pads)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, InputWireError> {
        self.check()?;
        encode(self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, InputWireError> {
        let value: Self = decode(bytes)?;
        value.check()?;
        Ok(value)
    }
}

impl InputPacketRef<'_> {
    pub fn write_to<'b>(&self, buf: &'b mut [u8]) -> Result<&'b [u8], InputWireError> {
        check_packet(self.events, self.state, self.pads)?;
        postcard::to_slice(self, buf)
            .map(|written| &*written)
            .map_err(postcard_error)
    }
}

impl InputMessage {
    pub fn to_bytes(&self) -> Result<Vec<u8>, InputWireError> {
        check_pads(&self.pads)?;
        encode(self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, InputWireError> {
        let value: Self = decode(bytes)?;
        check_pads(&value.pads)?;
        Ok(value)
    }
}
