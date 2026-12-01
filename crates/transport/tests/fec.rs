use coroom_transport::fec::{GroupDecoder, MAX_SOURCE_SYMBOLS, encode_repairs};

fn block(symbols: usize, size: usize) -> Vec<u8> {
    (0..symbols * size)
        .map(|i| (i as u8).wrapping_mul(17).wrapping_add(3))
        .collect()
}

fn sources(data: &[u8], size: usize, indices: impl Iterator<Item = u16>) -> Vec<(u16, Vec<u8>)> {
    indices
        .map(|i| {
            (
                i,
                data[usize::from(i) * size..(usize::from(i) + 1) * size].to_vec(),
            )
        })
        .collect()
}

#[test]
fn repairs_replace_lost_sources() {
    let size = 1184;
    let data = block(17, size);
    let repairs = encode_repairs(&data, size, 4).expect("repairs");
    assert_eq!(repairs.len(), 4);
    let mut decoder = GroupDecoder::new(17, size).expect("decoder");
    let sources = sources(&data, size, (0..17u16).filter(|i| ![2, 9, 16].contains(i)));
    let repairs = repairs
        .into_iter()
        .enumerate()
        .map(|(i, symbol)| (i as u16, symbol));
    assert_eq!(decoder.push(sources, repairs), Some(data));
}

#[test]
fn too_few_symbols_do_not_decode() {
    let size = 64;
    let data = block(5, size);
    let repairs = encode_repairs(&data, size, 1).expect("repairs");
    let mut decoder = GroupDecoder::new(5, size).expect("decoder");
    let sources = sources(&data, size, 0..3u16);
    assert_eq!(decoder.push(sources, [(0, repairs[0].clone())]), None);
}

#[test]
fn mismatched_symbols_are_ignored_without_panicking() {
    let mut decoder = GroupDecoder::new(4, 32).expect("decoder");
    assert_eq!(
        decoder.push([(0, vec![0; 31]), (9, vec![0; 32])], [(0, vec![1; 7])]),
        None
    );
    assert!(GroupDecoder::new(0, 32).is_none());
    assert!(GroupDecoder::new(MAX_SOURCE_SYMBOLS + 1, 32).is_none());
    assert!(encode_repairs(&[0; 33], 32, 1).is_none());
}
