#![no_main]

use coroom_proto::audio::{AudioHeader, is_audio_datagram, split_redundant, write_redundant};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = is_audio_datagram(data);
    if let Ok((header, rest)) = AudioHeader::parse(data) {
        let bytes = header.to_bytes();
        assert_eq!(&data[..bytes.len()], &bytes[..]);
        assert_eq!(rest.len(), data.len() - bytes.len());
        assert_eq!(AudioHeader::parse(&bytes).map(|(h, _)| h), Ok(header));
        if let Ok(((blocks, count), primary)) = split_redundant(header.flags, rest) {
            let mut again = Vec::new();
            write_redundant(&blocks[..count], &mut again);
            again.extend_from_slice(primary);
            assert_eq!(again, rest);
        }
    }
});
