use coroom_codec::{
    Backend, Codec, CodecError, Decoder, DecoderBackend, EncodedSlice, Encoder, EncoderConfig,
    PixelFormat, RawFrame, decoder_label, encoder_label,
};

struct NullCodec;

impl Encoder for NullCodec {
    fn codec(&self) -> Codec {
        Codec::Av1
    }

    fn backend(&self) -> Backend {
        Backend::Software
    }

    fn configure(&mut self, _config: &EncoderConfig) -> Result<(), CodecError> {
        Ok(())
    }

    fn set_bitrate(&mut self, _bitrate_kbps: u32) -> Result<(), CodecError> {
        Ok(())
    }

    fn request_keyframe(&mut self) {}

    fn encode(&mut self, _frame: &RawFrame) -> Result<Vec<EncodedSlice>, CodecError> {
        Ok(Vec::new())
    }
}

impl Decoder for NullCodec {
    fn codec(&self) -> Codec {
        Codec::Av1
    }

    fn backend(&self) -> DecoderBackend {
        DecoderBackend::Software
    }

    fn decode(&mut self, _slices: &[EncodedSlice]) -> Result<Option<RawFrame>, CodecError> {
        Err(CodecError::MissingReference)
    }

    fn reset(&mut self) {}
}

fn assert_send<T: Send + ?Sized>() {}

#[test]
fn encoder_and_decoder_are_send_and_object_safe() {
    assert_send::<dyn Encoder>();
    assert_send::<dyn Decoder>();
    let encoder: Box<dyn Encoder> = Box::new(NullCodec);
    let mut decoder: Box<dyn Decoder> = Box::new(NullCodec);
    assert_eq!(encoder.codec(), Codec::Av1);
    assert_eq!(decoder.decode(&[]), Err(CodecError::MissingReference));
}

#[test]
fn names_round_trip_and_read_in_english() {
    for codec in Codec::PREFERENCE {
        assert_eq!(Codec::from_id(codec.id()), Some(codec));
    }
    for backend in Backend::ALL {
        assert_eq!(Backend::from_id(backend.id()), Some(backend));
    }
    for backend in DecoderBackend::ALL {
        assert_eq!(DecoderBackend::from_id(backend.id()), Some(backend));
    }
    assert_eq!(Codec::from_id("AV1"), Some(Codec::Av1));
    assert_eq!(Codec::from_id("vp9"), None);
    assert_eq!(encoder_label(Codec::Av1, Backend::Software), "SVT-AV1");
    assert_eq!(decoder_label(Codec::Av1, DecoderBackend::Software), "dav1d");
    assert_eq!(
        CodecError::BackendUnavailable(Backend::Nvenc).to_string(),
        "the NVENC encoder is not available on this computer"
    );
}

#[test]
fn nv12_planes_are_split() {
    let frame = RawFrame::cpu(1, (4, 2), PixelFormat::Nv12, 4, (0..12).collect());
    let (y, uv) = frame.nv12_planes().unwrap();
    assert_eq!(y, &[0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(uv, &[8, 9, 10, 11]);
    assert_eq!(frame.luma(), Some(y));
    assert_eq!(RawFrame::nv12_len(4, 2), 12);
    assert!(frame.i420_planes().is_none());
}
