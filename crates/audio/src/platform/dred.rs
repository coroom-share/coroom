use opusic_c::{Decoder, ErrorCode};

pub(crate) const AVAILABLE: bool = cfg!(target_os = "linux");

pub(crate) enum Inner {
    Plain(Decoder),
    #[cfg(target_os = "linux")]
    Dred(Box<opusic_c::dred::Dred>),
}

impl Inner {
    pub(crate) fn new(decoder: Decoder, deep: bool) -> Result<Self, ErrorCode> {
        #[cfg(target_os = "linux")]
        if deep {
            return opusic_c::dred::Dred::new(decoder).map(|dred| Inner::Dred(Box::new(dred)));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = deep;
        Ok(Inner::Plain(decoder))
    }

    pub(crate) fn decoder(&mut self) -> &mut Decoder {
        match self {
            Inner::Plain(decoder) => decoder,
            #[cfg(target_os = "linux")]
            Inner::Dred(dred) => dred.decoder_mut(),
        }
    }

    pub(crate) fn decode_dred(&mut self, next: &[u8], frame: &mut [u16]) -> bool {
        match self {
            #[cfg(target_os = "linux")]
            Inner::Dred(dred) => dred
                .decode_to_slice(next, frame)
                .is_ok_and(|samples| samples > 0),
            Inner::Plain(_) => {
                let _ = (next, frame);
                false
            }
        }
    }
}
