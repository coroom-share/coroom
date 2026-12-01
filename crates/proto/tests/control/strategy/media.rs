use coroom_proto::control::{
    Capabilities, Chroma, Codec, ColorMatrix, ColorRange, ColorSpace, ColorTransfer,
    ControlMessage, DecoderBackend,
};
use proptest::prelude::*;

use super::track;

fn codec() -> impl Strategy<Value = Codec> {
    prop::sample::select(vec![Codec::H264, Codec::Hevc, Codec::Av1])
}

fn decoder_backend() -> impl Strategy<Value = DecoderBackend> {
    use DecoderBackend::*;
    prop::sample::select(vec![
        Vulkan, Nvdec, D3D12va, D3D11va, Vaapi, Software, MediaCodec,
    ])
}

pub fn message() -> impl Strategy<Value = ControlMessage> {
    prop_oneof![
        (
            prop::collection::vec((codec(), decoder_backend()), 0..8),
            any::<[u32; 3]>(),
            prop::collection::vec(codec(), 0..3),
            prop::collection::vec(codec(), 0..3),
            any::<bool>(),
        )
            .prop_map(
                |(decoders, [max_width, max_height, max_fps], yuv444, hdr10, can_host)| {
                    ControlMessage::Capabilities(Capabilities {
                        decoders,
                        max_width,
                        max_height,
                        max_fps,
                        yuv444,
                        hdr10,
                        can_host,
                    })
                }
            ),
        (codec(), any::<[u32; 3]>(), any::<[bool; 4]>()).prop_map(
            |(codec, [width, height, fps], [c444, bt2020, full, pq])| {
                ControlMessage::CodecSelected {
                    codec,
                    width,
                    height,
                    fps,
                    chroma: if c444 { Chroma::Yuv444 } else { Chroma::Yuv420 },
                    color: ColorSpace {
                        matrix: if bt2020 {
                            ColorMatrix::Bt2020
                        } else {
                            ColorMatrix::Bt709
                        },
                        range: if full {
                            ColorRange::Full
                        } else {
                            ColorRange::Limited
                        },
                        transfer: if pq {
                            ColorTransfer::Pq
                        } else {
                            ColorTransfer::Sdr
                        },
                    },
                }
            }
        ),
        (any::<i32>(), any::<i32>(), any::<bool>(), any::<u64>()).prop_map(
            |(x, y, visible, shape_id)| ControlMessage::Cursor {
                x,
                y,
                visible,
                shape_id
            }
        ),
        (
            any::<u64>(),
            any::<[u16; 4]>(),
            prop::collection::vec(any::<u8>(), 0..256)
        )
            .prop_map(|(shape_id, [width, height, hotspot_x, hotspot_y], rgba)| {
                ControlMessage::CursorShape {
                    shape_id,
                    width,
                    height,
                    hotspot_x,
                    hotspot_y,
                    rgba,
                }
            }),
        (any::<bool>(), prop::option::of(1u8..=8)).prop_map(|(keyboard_mouse, gamepad_slot)| {
            ControlMessage::InputPermissions {
                keyboard_mouse,
                gamepad_slot,
            }
        }),
        any::<[u32; 2]>()
            .prop_map(|[width, height]| ControlMessage::HostFrameSize { width, height }),
        (any::<[u32; 6]>(), any::<[u64; 3]>()).prop_map(
            |(
                [
                    samples,
                    p50_us,
                    p95_us,
                    queue_p50_us,
                    network_p50_us,
                    inject_p50_us,
                ],
                [applied, dropped, repaired],
            )| {
                ControlMessage::InputReport {
                    samples,
                    p50_us,
                    p95_us,
                    applied,
                    dropped,
                    queue_p50_us,
                    network_p50_us,
                    inject_p50_us,
                    repaired,
                }
            }
        ),
        (track(), any::<u32>(), any::<[u8; 2]>(), any::<u32>()).prop_map(
            |(track, sample_rate, [channels, frame_ms], bitrate)| ControlMessage::AudioConfig {
                track,
                sample_rate,
                channels,
                frame_ms,
                bitrate,
            }
        ),
    ]
}
