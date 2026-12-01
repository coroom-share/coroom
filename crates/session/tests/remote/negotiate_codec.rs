use coroom_session::codec::{Backend, Codec, DecoderBackend};
use coroom_session::remote::negotiate::{
    GuestCapabilities, choose_codec, codec_from_wire, codec_to_wire, shape_from_message,
    shape_to_message,
};
use coroom_session::transport::proto::control::ControlMessage;

const SW: DecoderBackend = DecoderBackend::Software;

#[test]
fn the_common_codec_wins_and_av1_is_preferred() {
    let host = [
        (Codec::Av1, Backend::Software),
        (Codec::H264, Backend::Software),
    ];
    assert_eq!(
        choose_codec(&host, &[vec![(Codec::H264, SW)]]),
        Some(Codec::H264)
    );
    assert_eq!(
        choose_codec(&host, &[vec![(Codec::Av1, SW), (Codec::H264, SW)]]),
        Some(Codec::Av1)
    );
    assert_eq!(
        choose_codec(
            &host,
            &[
                vec![(Codec::Av1, SW), (Codec::H264, SW)],
                vec![(Codec::H264, SW)]
            ]
        ),
        Some(Codec::H264)
    );
    assert_eq!(choose_codec(&host, &[]), None);
    assert_eq!(choose_codec(&host, &[vec![(Codec::Hevc, SW)]]), None);
    assert_eq!(choose_codec(&[], &[vec![(Codec::H264, SW)]]), None);
}

#[test]
fn hardware_beats_the_codec_order() {
    let host = [
        (Codec::Av1, Backend::Software),
        (Codec::H264, Backend::Nvenc),
        (Codec::H264, Backend::Software),
    ];
    let guest = vec![(Codec::Av1, SW), (Codec::H264, SW)];
    assert_eq!(choose_codec(&host, &[guest]), Some(Codec::H264));
    let host = [
        (Codec::Av1, Backend::VulkanVideo),
        (Codec::Hevc, Backend::VulkanVideo),
        (Codec::H264, Backend::Software),
    ];
    let guest = vec![
        (Codec::Av1, DecoderBackend::Vulkan),
        (Codec::Hevc, DecoderBackend::Nvdec),
        (Codec::H264, SW),
    ];
    assert_eq!(choose_codec(&host, &[guest]), Some(Codec::Av1));
    let guest = vec![
        (Codec::Av1, SW),
        (Codec::Hevc, DecoderBackend::Vaapi),
        (Codec::H264, SW),
    ];
    assert_eq!(choose_codec(&host, &[guest]), Some(Codec::Hevc));
}

#[test]
fn capabilities_and_shapes_round_trip_through_the_wire() {
    let mut caps = GuestCapabilities::new(vec![
        (Codec::Av1, DecoderBackend::Vulkan),
        (Codec::H264, SW),
    ]);
    caps.hdr10 = vec![Codec::Av1];
    caps.can_host = false;
    let ControlMessage::Capabilities(wire) = caps.to_message() else {
        panic!("expected Capabilities");
    };
    assert_eq!(GuestCapabilities::from_wire(&wire), caps);
    for codec in Codec::PREFERENCE {
        assert_eq!(codec_from_wire(codec_to_wire(codec)), codec);
    }

    let shape = coroom_session::capture::synthetic::cursor_shape();
    let Some(ControlMessage::CursorShape {
        shape_id,
        width,
        height,
        hotspot_x,
        hotspot_y,
        rgba,
    }) = shape_to_message(&shape)
    else {
        panic!("expected CursorShape");
    };
    let back = shape_from_message(shape_id, (width, height), (hotspot_x, hotspot_y), rgba)
        .expect("valid shape");
    assert_eq!(*back, shape);
    assert!(shape_from_message(1, (2, 2), (0, 0), vec![0; 3]).is_none());
}
