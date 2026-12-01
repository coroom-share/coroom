use std::time::Instant;

use coroom_proto::media::ObjectHeader;

use super::group::{GroupState, Recovery, finish};
use crate::fec::GroupDecoder;
use crate::media::frame::ReceiverStats;

pub(super) fn complete(
    state: &mut GroupState,
    header: &ObjectHeader,
    payload: &[u8],
    now: Instant,
    stats: &mut ReceiverStats,
) {
    let count = usize::from(header.object_count);
    if state.have == count {
        let data: Vec<u8> = state.sources.iter().flatten().flatten().copied().collect();
        finish(state, &data, now, stats, Recovery::Direct);
        return;
    }
    let Some(size) = state.symbol_size else {
        return;
    };
    if state.have + state.repairs.len() < count {
        return;
    }
    let pad = |index: u16, mut data: Vec<u8>| {
        data.resize(size, 0);
        (index, data)
    };
    let decoded = match &mut state.decoder {
        Some(decoder) if !header.is_repair() => {
            decoder.push([pad(header.object, payload.to_vec())], [])
        }
        Some(decoder) => decoder.push([], [(header.object, payload.to_vec())]),
        None => GroupDecoder::new(count, size).and_then(|mut decoder| {
            let sources: Vec<(u16, Vec<u8>)> = state
                .sources
                .iter()
                .enumerate()
                .filter_map(|(index, source)| source.clone().map(|data| pad(index as u16, data)))
                .collect();
            let result = decoder.push(sources, state.repairs.clone());
            state.decoder = Some(decoder);
            result
        }),
    };
    if let Some(block) = decoded {
        finish(state, &block, now, stats, Recovery::Fec);
    }
}
