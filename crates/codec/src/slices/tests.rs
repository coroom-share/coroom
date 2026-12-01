use super::*;

fn nal(header: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 1, header];
    out.extend_from_slice(body);
    out
}

fn one(range: Range<usize>) -> Vec<Range<usize>> {
    std::iter::once(range).collect()
}

fn pieces<'a>(data: &'a [u8], ranges: &[Range<usize>]) -> Vec<&'a [u8]> {
    ranges.iter().map(|range| &data[range.clone()]).collect()
}

#[test]
fn h264_slices_carry_their_parameter_sets() {
    let sps = nal(0x67, &[1, 2, 3]);
    let pps = nal(0x68, &[4]);
    let slices: Vec<Vec<u8>> = (0..4).map(|i| nal(0x65, &[0x88, i, 7])).collect();
    let end = nal(0x0B, &[]);
    let mut data = Vec::new();
    for part in [&sps, &pps].into_iter().chain(slices.iter()).chain([&end]) {
        data.extend_from_slice(part);
    }
    let ranges = split_slices(Codec::H264, &data);
    assert_eq!(ranges.len(), 4);
    let parts = pieces(&data, &ranges);
    assert_eq!(parts[0], [sps.as_slice(), &pps, &slices[0]].concat());
    assert_eq!(parts[1], slices[1].as_slice());
    assert_eq!(parts[3], [slices[3].as_slice(), &end].concat());
    assert_eq!(parts.concat(), data, "no gaps or overlaps");
}

#[test]
fn three_byte_start_codes_and_p_slices() {
    let mut data = vec![0, 0, 1, 0x41, 0xE0, 1];
    data.extend_from_slice(&[0, 0, 1, 0x41, 0x50, 2]);
    data.extend_from_slice(&[0, 0, 1, 0x06, 9]);
    data.extend_from_slice(&[0, 0, 0, 1, 0x41, 0x30, 3]);
    let ranges = split_slices(Codec::H264, &data);
    let parts = pieces(&data, &ranges);
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0], [0, 0, 1, 0x41, 0xE0, 1]);
    assert_eq!(parts[2], [0, 0, 1, 0x06, 9, 0, 0, 0, 1, 0x41, 0x30, 3]);
}

#[test]
fn hevc_vcl_types_open_slices() {
    let header = |kind: u8| kind << 1;
    let mut data = Vec::new();
    for kind in [32, 33, 34, 19, 19, 1] {
        data.extend_from_slice(&[0, 0, 0, 1, header(kind), 1, 0xAA]);
    }
    let ranges = split_slices(Codec::Hevc, &data);
    assert_eq!(ranges.len(), 3);
    assert_eq!(ranges[0], 0..28);
    assert_eq!(pieces(&data, &ranges).concat(), data);
}

fn obu(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![(kind << 3) | 0x02, payload.len() as u8];
    out.extend_from_slice(payload);
    out
}

#[test]
fn av1_tile_groups_become_slices() {
    let td = obu(2, &[]);
    let seq = obu(1, &[1, 2, 3]);
    let frame = obu(OBU_FRAME, &[9; 5]);
    let tg2 = obu(OBU_TILE_GROUP, &[8; 4]);
    let data = [td.as_slice(), &seq, &frame, &tg2].concat();
    let ranges = split_slices(Codec::Av1, &data);
    let parts = pieces(&data, &ranges);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], [td.as_slice(), &seq, &frame].concat());
    assert_eq!(parts[1], tg2.as_slice());

    let fh = obu(OBU_FRAME_HEADER, &[1]);
    let tg1 = obu(OBU_TILE_GROUP, &[2, 2]);
    let data = [td.as_slice(), &fh, &tg1, &tg2].concat();
    let parts = pieces(&data, &split_slices(Codec::Av1, &data));
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert_eq!(parts[0], [td.as_slice(), &fh, &tg1].concat());
    assert_eq!(parts[1], tg2.as_slice());

    let data = [td.as_slice(), &frame].concat();
    assert_eq!(split_slices(Codec::Av1, &data), one(0..data.len()));
}

#[test]
fn garbage_is_a_single_slice() {
    let data = [0xFFu8, 1, 2, 3];
    assert_eq!(split_slices(Codec::H264, &data), one(0..4));
    assert_eq!(split_slices(Codec::Av1, &[0x80, 0]), one(0..2));
    assert!(split_slices(Codec::Hevc, &[]).is_empty());
    assert_eq!(split_slices(Codec::Av1, &[0x32, 9, 1]), one(0..3));
    assert_eq!(leb128(&[0x80, 0x01]), Some((128, 2)));
}
