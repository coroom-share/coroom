use raptorq::{
    EncodingPacket, ObjectTransmissionInformation, PayloadId, SourceBlockDecoder,
    SourceBlockEncoder,
};

pub const MAX_SOURCE_SYMBOLS: usize = 56_403;

fn oti(symbols: usize, symbol_size: usize) -> Option<ObjectTransmissionInformation> {
    if symbols == 0 || symbols > MAX_SOURCE_SYMBOLS || symbol_size == 0 {
        return None;
    }
    let symbol_size = u16::try_from(symbol_size).ok()?;
    Some(ObjectTransmissionInformation::new(
        (symbols * usize::from(symbol_size)) as u64,
        symbol_size,
        1,
        1,
        1,
    ))
}

pub fn encode_repairs(data: &[u8], symbol_size: usize, repairs: u32) -> Option<Vec<Vec<u8>>> {
    if repairs == 0 || symbol_size == 0 || !data.len().is_multiple_of(symbol_size) {
        return None;
    }
    let config = oti(data.len() / symbol_size, symbol_size)?;
    let encoder = SourceBlockEncoder::new(0, &config, data);
    Some(
        encoder
            .repair_packets(0, repairs)
            .into_iter()
            .map(|packet| packet.split().1)
            .collect(),
    )
}

pub struct GroupDecoder {
    decoder: SourceBlockDecoder,
    symbols: usize,
    symbol_size: usize,
    first_repair: u32,
}

impl std::fmt::Debug for GroupDecoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GroupDecoder")
            .field("symbols", &self.symbols)
            .field("symbol_size", &self.symbol_size)
            .finish_non_exhaustive()
    }
}

impl GroupDecoder {
    pub fn new(symbols: usize, symbol_size: usize) -> Option<Self> {
        let config = oti(symbols, symbol_size)?;
        let first_repair = u32::try_from(symbols).ok()?;
        Some(Self {
            decoder: SourceBlockDecoder::new(0, &config, (symbols * symbol_size) as u64),
            symbols,
            symbol_size,
            first_repair,
        })
    }

    pub fn symbol_size(&self) -> usize {
        self.symbol_size
    }

    pub fn push(
        &mut self,
        sources: impl IntoIterator<Item = (u16, Vec<u8>)>,
        repairs: impl IntoIterator<Item = (u16, Vec<u8>)>,
    ) -> Option<Vec<u8>> {
        let size = self.symbol_size;
        let symbols = self.symbols;
        let first_repair = self.first_repair;
        let packets = sources
            .into_iter()
            .filter(|(index, data)| usize::from(*index) < symbols && data.len() == size)
            .map(|(index, data)| EncodingPacket::new(PayloadId::new(0, u32::from(index)), data))
            .chain(
                repairs
                    .into_iter()
                    .filter(|(_, data)| data.len() == size)
                    .map(|(index, data)| {
                        EncodingPacket::new(
                            PayloadId::new(0, first_repair + u32::from(index)),
                            data,
                        )
                    }),
            );
        self.decoder.decode(packets)
    }
}
