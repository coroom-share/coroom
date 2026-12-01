use coroom_codec::color::{Matrix, Range, Transfer};
use coroom_codec::{Chroma, Codec, ColorSpace, DecoderBackend, VideoFormat};
use coroom_transport::proto::control;

pub fn format_to_wire(format: VideoFormat) -> (control::Chroma, control::ColorSpace) {
    let chroma = match format.chroma {
        Chroma::Yuv420 => control::Chroma::Yuv420,
        Chroma::Yuv444 => control::Chroma::Yuv444,
    };
    let color = control::ColorSpace {
        matrix: match format.color.matrix {
            Matrix::Bt709 => control::ColorMatrix::Bt709,
            Matrix::Bt2020 => control::ColorMatrix::Bt2020,
        },
        range: match format.color.range {
            Range::Limited => control::ColorRange::Limited,
            Range::Full => control::ColorRange::Full,
        },
        transfer: match format.color.transfer {
            Transfer::Sdr => control::ColorTransfer::Sdr,
            Transfer::Pq => control::ColorTransfer::Pq,
        },
    };
    (chroma, color)
}

pub fn format_from_wire(chroma: control::Chroma, color: control::ColorSpace) -> VideoFormat {
    VideoFormat {
        chroma: match chroma {
            control::Chroma::Yuv420 => Chroma::Yuv420,
            control::Chroma::Yuv444 => Chroma::Yuv444,
        },
        color: ColorSpace {
            matrix: match color.matrix {
                control::ColorMatrix::Bt709 => Matrix::Bt709,
                control::ColorMatrix::Bt2020 => Matrix::Bt2020,
            },
            range: match color.range {
                control::ColorRange::Limited => Range::Limited,
                control::ColorRange::Full => Range::Full,
            },
            transfer: match color.transfer {
                control::ColorTransfer::Sdr => Transfer::Sdr,
                control::ColorTransfer::Pq => Transfer::Pq,
            },
        },
    }
}

pub fn codec_to_wire(codec: Codec) -> control::Codec {
    match codec {
        Codec::H264 => control::Codec::H264,
        Codec::Hevc => control::Codec::Hevc,
        Codec::Av1 => control::Codec::Av1,
    }
}

pub fn codec_from_wire(codec: control::Codec) -> Codec {
    match codec {
        control::Codec::H264 => Codec::H264,
        control::Codec::Hevc => Codec::Hevc,
        control::Codec::Av1 => Codec::Av1,
    }
}

pub(super) fn decoder_to_wire(backend: DecoderBackend) -> control::DecoderBackend {
    match backend {
        DecoderBackend::Vulkan => control::DecoderBackend::Vulkan,
        DecoderBackend::Nvdec => control::DecoderBackend::Nvdec,
        DecoderBackend::D3D12va => control::DecoderBackend::D3D12va,
        DecoderBackend::D3D11va => control::DecoderBackend::D3D11va,
        DecoderBackend::Vaapi => control::DecoderBackend::Vaapi,
        DecoderBackend::Software => control::DecoderBackend::Software,
        DecoderBackend::MediaCodec => control::DecoderBackend::MediaCodec,
    }
}

pub(super) fn decoder_from_wire(backend: control::DecoderBackend) -> DecoderBackend {
    match backend {
        control::DecoderBackend::Vulkan => DecoderBackend::Vulkan,
        control::DecoderBackend::Nvdec => DecoderBackend::Nvdec,
        control::DecoderBackend::D3D12va => DecoderBackend::D3D12va,
        control::DecoderBackend::D3D11va => DecoderBackend::D3D11va,
        control::DecoderBackend::Vaapi => DecoderBackend::Vaapi,
        control::DecoderBackend::Software => DecoderBackend::Software,
        control::DecoderBackend::MediaCodec => DecoderBackend::MediaCodec,
    }
}
