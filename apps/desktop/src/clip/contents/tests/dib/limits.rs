use super::*;

#[test]
fn what_cannot_be_read_whole_is_refused() {
    let whole = Dib {
        after: words(&[1, 2, 3, 4]),
        ..Dib::default()
    };
    let bytes = whole.bytes();
    assert!(decode(&bytes).is_some());
    for cut in 0..bytes.len() {
        assert_eq!(decode(&bytes[..cut]), None, "cut at {cut}");
    }
    let refused = |change: fn(&mut Dib)| {
        let mut dib = Dib {
            after: (0..=255).cycle().take(4096).collect(),
            ..Dib::default()
        };
        change(&mut dib);
        assert_eq!(decode(&dib.bytes()), None);
    };
    refused(|dib| dib.width = 0);
    refused(|dib| dib.width = -2);
    refused(|dib| dib.height = 0);
    refused(|dib| dib.height = i32::MIN);
    refused(|dib| (dib.width, dib.height, dib.bits) = (i32::MAX, i32::MAX, 1));
    refused(|dib| (dib.width, dib.height, dib.bits) = (1 << 13, 1 << 14, 1));
    refused(|dib| (dib.bits, dib.compression) = (8, 1));
    refused(|dib| (dib.bits, dib.compression) = (24, 3));
    refused(|dib| dib.compression = 6);
    refused(|dib| dib.size = 36);
    refused(|dib| dib.bits = 0);
    refused(|dib| dib.bits = 64);
}

#[test]
fn a_damaged_header_never_breaks_the_reader() {
    let dib = Dib {
        size: 124,
        compression: 3,
        masks: [RGB[0], RGB[1], RGB[2], ALPHA],
        after: words(&[1, 2, 3, 4]),
        ..Dib::default()
    };
    let bytes = dib.bytes();
    for at in 0..bytes.len() {
        for value in [0, 1, 2, 4, 8, 16, 24, 32, 0x7F, 0x80, 0xFF] {
            let mut damaged = bytes.clone();
            damaged[at] = value;
            if let Some(Offered::Rgba {
                width,
                height,
                data,
            }) = decode(&damaged)
            {
                assert_eq!(data.len(), width as usize * height as usize * 4);
            }
        }
    }
}
