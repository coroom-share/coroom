#[derive(Debug, Clone, Copy)]
pub struct SignatureDomain {
    pub name: &'static str,
    pub first_byte: fn(u8) -> bool,
    pub min_len: usize,
    pub max_len: usize,
}

impl SignatureDomain {
    pub fn admits(&self, message: &[u8]) -> bool {
        message.first().is_some_and(|byte| (self.first_byte)(*byte))
            && (self.min_len..=self.max_len).contains(&message.len())
    }

    pub fn disjoint(&self, other: &SignatureDomain) -> bool {
        let lengths_overlap = self.min_len <= other.max_len && other.min_len <= self.max_len;
        let bytes_overlap =
            (0..=u8::MAX).any(|byte| (self.first_byte)(byte) && (other.first_byte)(byte));
        !(lengths_overlap && bytes_overlap)
    }
}

fn host_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'['
}

pub const MAX_HOST_LENGTH: usize = 253;

pub const DEVICE_CHALLENGE_LENGTH: usize = 32;

pub const SIGNATURE_DOMAINS: &[SignatureDomain] = &[
    SignatureDomain {
        name: "device challenge",
        first_byte: host_byte,
        min_len: 1 + DEVICE_CHALLENGE_LENGTH,
        max_len: MAX_HOST_LENGTH + 2 + DEVICE_CHALLENGE_LENGTH,
    },
    SignatureDomain {
        name: "signed X-Wing key",
        first_byte: |byte| byte == b'c',
        min_len: 20 + 32 + 1216,
        max_len: 20 + 32 + 1216,
    },
    SignatureDomain {
        name: "X25519 pairwise offer",
        first_byte: |byte| byte == 0x00,
        min_len: 2 + 19 + 64 + 32,
        max_len: usize::MAX,
    },
    SignatureDomain {
        name: "X-Wing pairwise offer",
        first_byte: |byte| byte == 0x64,
        min_len: 2 + 19 + 64 + 1120,
        max_len: usize::MAX,
    },
    SignatureDomain {
        name: "MLS SignWithLabel",
        first_byte: |byte| (0x10..=0x1f).contains(&byte),
        min_len: 1,
        max_len: usize::MAX,
    },
    SignatureDomain {
        name: "TLS 1.3 CertificateVerify",
        first_byte: |byte| byte == 0x20,
        min_len: 64 + 34,
        max_len: usize::MAX,
    },
    SignatureDomain {
        name: "hybrid signature (pq-sign)",
        first_byte: |byte| byte == 0x01,
        min_len: 28,
        max_len: usize::MAX,
    },
    SignatureDomain {
        name: "ML-DSA key binding (pq-sign)",
        first_byte: |byte| byte == 0x02,
        min_len: 22 + 32 + 1952,
        max_len: 22 + 32 + 1952,
    },
];
