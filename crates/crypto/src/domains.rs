mod signature;

use crate::{chat, hpke, input, mls, safety, sealed};

pub use signature::{DEVICE_CHALLENGE_LENGTH, MAX_HOST_LENGTH, SIGNATURE_DOMAINS, SignatureDomain};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    HkdfSalt,
    HkdfInfo,
    MlsExporter,
    HpkeInfo,
    HpkeExport,
    Hash,
    Signature,
    MlDsaContext,
    Magic,
    AeadAad,
}

#[derive(Debug, Clone, Copy)]
pub struct Label {
    pub name: &'static str,
    pub kind: Use,
    pub secret: Option<&'static str>,
    pub bytes: &'static [u8],
}

const fn label(
    name: &'static str,
    kind: Use,
    secret: Option<&'static str>,
    bytes: &'static [u8],
) -> Label {
    Label {
        name,
        kind,
        secret,
        bytes,
    }
}

const PAIRWISE: Option<&str> = Some("pairwise secret");
const HPKE_SEAL: Option<&str> = Some("HPKE seal");
const HPKE_PAIRWISE: Option<&str> = Some("HPKE pairwise");
const MLS_EXPORTER: Option<&str> = Some("MLS exporter");
const PORTAL: Option<&str> = Some("portal secret");
const CHAT_IMAGE: Option<&str> = Some("chat image key");
#[cfg(any(feature = "pq", feature = "pq-sign"))]
const ED25519_SEED: Option<&str> = Some("Ed25519 seed");

pub fn labels() -> Vec<Label> {
    let mut all = vec![
        label("input::SALT", Use::HkdfSalt, PAIRWISE, input::SALT),
        label(
            "input::GUEST_TO_HOST",
            Use::HkdfInfo,
            PAIRWISE,
            input::GUEST_TO_HOST,
        ),
        label(
            "input::HOST_TO_GUEST",
            Use::HkdfInfo,
            PAIRWISE,
            input::HOST_TO_GUEST,
        ),
        label("input::KEY_ID", Use::HkdfInfo, PAIRWISE, input::KEY_ID),
        label(
            "hpke::SEAL_LABEL",
            Use::HpkeInfo,
            HPKE_SEAL,
            hpke::SEAL_LABEL,
        ),
        label(
            "hpke::PAIRWISE_LABEL",
            Use::HpkeInfo,
            HPKE_PAIRWISE,
            hpke::PAIRWISE_LABEL,
        ),
        label(
            "hpke::PAIRWISE_EXPORT_CONTEXT",
            Use::HpkeExport,
            HPKE_PAIRWISE,
            hpke::PAIRWISE_EXPORT_CONTEXT,
        ),
        label(
            "mls::SFRAME_EXPORTER_LABEL",
            Use::MlsExporter,
            MLS_EXPORTER,
            mls::SFRAME_EXPORTER_LABEL.as_bytes(),
        ),
        label(
            "chat::CHAT_EXPORTER_LABEL",
            Use::MlsExporter,
            MLS_EXPORTER,
            chat::CHAT_EXPORTER_LABEL.as_bytes(),
        ),
        label(
            "chat::IMAGE_LABEL",
            Use::AeadAad,
            CHAT_IMAGE,
            chat::IMAGE_LABEL,
        ),
        label("safety::LABEL", Use::Hash, None, safety::LABEL),
        label("sealed::SALT", Use::HkdfSalt, PORTAL, sealed::SALT),
        label("sealed::INFO", Use::HkdfInfo, PORTAL, sealed::INFO),
        label("sealed::MAGIC", Use::Magic, None, sealed::MAGIC),
    ];
    #[cfg(feature = "pq")]
    all.extend([
        label(
            "hpke::XWING_SEED_SALT",
            Use::HkdfSalt,
            ED25519_SEED,
            hpke::XWING_SEED_SALT,
        ),
        label(
            "hpke::XWING_KEY_SIGNATURE_LABEL",
            Use::Signature,
            None,
            hpke::XWING_KEY_SIGNATURE_LABEL,
        ),
    ]);
    #[cfg(feature = "pq-sign")]
    {
        use crate::hybrid;
        all.extend([
            label(
                "hybrid::ML_DSA_SEED_SALT",
                Use::HkdfSalt,
                ED25519_SEED,
                hybrid::ML_DSA_SEED_SALT,
            ),
            label(
                "hybrid::HYBRID_SIGNATURE_PREFIX",
                Use::Signature,
                None,
                hybrid::HYBRID_SIGNATURE_PREFIX,
            ),
            label(
                "hybrid::ML_DSA_CONTEXT",
                Use::MlDsaContext,
                None,
                hybrid::ML_DSA_CONTEXT,
            ),
            label(
                "hybrid::ML_DSA_KEY_BINDING_PREFIX",
                Use::Signature,
                None,
                hybrid::ML_DSA_KEY_BINDING_PREFIX,
            ),
        ]);
    }
    all
}

#[cfg(test)]
mod tests;
