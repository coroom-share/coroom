use coroom_session::codec::{Backend, Codec, DecoderBackend, DecoderSet, EncoderSet, VideoFormat};
use coroom_session::remote::negotiate::{
    GuestCapabilities, choose_format, format_from_wire, format_shortfall, format_to_wire,
};

const SW: DecoderBackend = DecoderBackend::Software;

#[test]
fn the_format_needs_everyone() {
    let wanted = [
        VideoFormat::HDR10_420,
        VideoFormat::SDR_444,
        VideoFormat::SDR_420,
    ];
    let nvenc = EncoderSet::new([
        (Codec::Hevc, Backend::Nvenc),
        (Codec::Av1, Backend::Software),
    ]);
    let mut full = GuestCapabilities::new(vec![(Codec::Hevc, SW), (Codec::Av1, SW)]);
    full.yuv444 = vec![Codec::Hevc, Codec::Av1];
    full.hdr10 = vec![Codec::Hevc, Codec::Av1];
    let plain = GuestCapabilities::new(vec![(Codec::Hevc, SW)]);
    let only_full = std::slice::from_ref(&full);
    assert_eq!(
        choose_format(Codec::Hevc, &wanted, &nvenc, only_full),
        VideoFormat::HDR10_420
    );
    assert_eq!(
        choose_format(Codec::Hevc, &wanted[1..], &nvenc, only_full),
        VideoFormat::SDR_444
    );
    assert_eq!(
        choose_format(Codec::Hevc, &wanted, &nvenc, &[full.clone(), plain]),
        VideoFormat::SDR_420,
        "a guest without 4:4:4 or HDR brings everyone down"
    );
    assert_eq!(
        choose_format(Codec::Av1, &wanted[1..], &nvenc, only_full),
        VideoFormat::SDR_420
    );
    assert_eq!(
        choose_format(Codec::Av1, &wanted, &nvenc, &[full]),
        VideoFormat::HDR10_420
    );
    let set = DecoderSet::new([(Codec::Av1, SW), (Codec::H264, SW)]);
    let caps = GuestCapabilities::from_decoders(&set, true, true);
    assert_eq!(caps.yuv444, vec![Codec::Av1], "OpenH264 does not do 4:4:4");
    assert_eq!(caps.hdr10, vec![Codec::Av1]);
    let off = GuestCapabilities::from_decoders(&set, false, false);
    assert!(off.yuv444.is_empty() && off.hdr10.is_empty());
    let nvdec = DecoderSet::new([(Codec::Hevc, DecoderBackend::Nvdec), (Codec::Hevc, SW)]);
    let caps = GuestCapabilities::from_decoders(&nvdec, true, true);
    assert!(caps.yuv444.is_empty(), "{:?}", caps.yuv444);
    assert_eq!(caps.hdr10, vec![Codec::Hevc]);
    let software_only = GuestCapabilities::from_decoders(
        &nvdec.without(&[(Codec::Hevc, DecoderBackend::Nvdec)]),
        true,
        false,
    );
    assert_eq!(software_only.yuv444, vec![Codec::Hevc]);
    for format in wanted {
        let (chroma, color) = format_to_wire(format);
        assert_eq!(format_from_wire(chroma, color), format);
    }
}

#[test]
fn the_host_is_told_why_444_is_not_used() {
    let host = EncoderSet::new([(Codec::Hevc, Backend::VulkanVideo)]);
    let with = GuestCapabilities {
        yuv444: vec![Codec::Hevc],
        ..GuestCapabilities::new(vec![(Codec::Hevc, SW)])
    };
    let without = GuestCapabilities::new(vec![(Codec::Hevc, SW)]);
    let guests = vec![("Bea".to_owned(), with), ("Nahu".to_owned(), without)];
    let caps: Vec<GuestCapabilities> = guests.iter().map(|(_, c)| c.clone()).collect();
    let candidates = [VideoFormat::SDR_444, VideoFormat::SDR_420];
    let chosen = choose_format(Codec::Hevc, &candidates, &host, &caps);
    assert_eq!(chosen, VideoFormat::SDR_420);
    let note =
        format_shortfall(Codec::Hevc, candidates[0], chosen, &host, &guests).expect("notice");
    assert!(note.contains("Nahu does not accept it"), "{note}");
    assert!(!note.contains("Bea"), "{note}");
    let software = EncoderSet::new([(Codec::H264, Backend::Software)]);
    let note =
        format_shortfall(Codec::H264, candidates[0], chosen, &software, &guests).expect("notice");
    assert!(
        note.contains("this computer does not encode H.264 in 4:4:4"),
        "{note}"
    );
    assert_eq!(
        format_shortfall(Codec::Hevc, chosen, chosen, &host, &guests),
        None
    );
}
