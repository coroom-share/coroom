use std::fmt;

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use sha2::Sha256;
use zeroize::Zeroizing;

use super::window::ReplayWindow;
use super::{
    Channel, GUEST_TO_HOST, HEADER_LEN, HOST_TO_GUEST, InputCryptoError, KEY_ID, OVERHEAD, Role,
    SALT,
};
use crate::hpke::PairwiseSecret;

#[derive(Debug, PartialEq, Eq)]
pub struct Opened<'a> {
    pub channel: Channel,
    pub seq: u64,
    pub plaintext: &'a [u8],
}

pub struct InputCipher {
    seal_key: LessSafeKey,
    open_key: LessSafeKey,
    seal_direction: u8,
    open_direction: u8,
    key_id: u32,
    next_seal: [u64; 2],
    windows: [ReplayWindow; 2],
}

impl fmt::Debug for InputCipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputCipher")
            .field("key_id", &format_args!("{:#010x}", self.key_id))
            .field("next_seal", &self.next_seal)
            .finish_non_exhaustive()
    }
}

fn crypto_error(err: impl fmt::Display) -> InputCryptoError {
    InputCryptoError::Crypto(err.to_string())
}

fn aes_key(hkdf: &hkdf::Hkdf<Sha256>, info: &[u8]) -> Result<LessSafeKey, InputCryptoError> {
    let mut key = Zeroizing::new([0u8; 32]);
    hkdf.expand(info, key.as_mut()).map_err(crypto_error)?;
    let key = UnboundKey::new(&AES_256_GCM, key.as_slice()).map_err(crypto_error)?;
    Ok(LessSafeKey::new(key))
}

fn nonce(direction: u8, channel: Channel, seq: u64) -> Nonce {
    let mut nonce = [0u8; NONCE_LEN];
    nonce[0] = direction;
    nonce[1] = channel as u8;
    nonce[4..].copy_from_slice(&seq.to_be_bytes());
    Nonce::assume_unique_for_key(nonce)
}

impl InputCipher {
    pub fn from_pairwise(
        secret: &PairwiseSecret,
        role: Role,
    ) -> Result<InputCipher, InputCryptoError> {
        let hkdf = hkdf::Hkdf::<Sha256>::new(Some(SALT), secret.as_slice());
        let guest_to_host = aes_key(&hkdf, GUEST_TO_HOST)?;
        let host_to_guest = aes_key(&hkdf, HOST_TO_GUEST)?;
        let mut id = [0u8; 4];
        hkdf.expand(KEY_ID, &mut id).map_err(crypto_error)?;
        let (seal_key, open_key, seal_direction, open_direction) = match role {
            Role::Guest => (guest_to_host, host_to_guest, 0, 1),
            Role::Host => (host_to_guest, guest_to_host, 1, 0),
        };
        Ok(InputCipher {
            seal_key,
            open_key,
            seal_direction,
            open_direction,
            key_id: u32::from_be_bytes(id),
            next_seal: [0; 2],
            windows: Default::default(),
        })
    }

    pub fn key_id(&self) -> u32 {
        self.key_id
    }

    pub fn next_seq(&self, channel: Channel) -> u64 {
        self.next_seal[channel.index()]
    }

    pub fn seal(
        &mut self,
        channel: Channel,
        seq: u64,
        plaintext: &[u8],
        out: &mut Vec<u8>,
    ) -> Result<(), InputCryptoError> {
        let next = self.next_seal[channel.index()];
        if seq < next || seq == u64::MAX {
            return Err(InputCryptoError::SequenceReused { seq, next });
        }
        let start = out.len();
        out.push(channel as u8);
        out.extend_from_slice(&seq.to_be_bytes());
        out.extend_from_slice(plaintext);
        let (header, body) = out[start..].split_at_mut(HEADER_LEN);
        let tag = self
            .seal_key
            .seal_in_place_separate_tag(
                nonce(self.seal_direction, channel, seq),
                Aad::from(&*header),
                body,
            )
            .map_err(|_| crypto_error("AES-GCM could not seal"))?;
        out.extend_from_slice(tag.as_ref());
        self.next_seal[channel.index()] = seq + 1;
        Ok(())
    }

    pub fn open<'a>(
        &mut self,
        data: &[u8],
        out: &'a mut Vec<u8>,
    ) -> Result<Opened<'a>, InputCryptoError> {
        if data.len() < OVERHEAD {
            return Err(InputCryptoError::Malformed);
        }
        let (header, body) = data.split_at(HEADER_LEN);
        let channel = Channel::from_byte(header[0]).ok_or(InputCryptoError::Malformed)?;
        let seq_bytes: [u8; 8] = header[1..]
            .try_into()
            .map_err(|_| InputCryptoError::Malformed)?;
        let seq = u64::from_be_bytes(seq_bytes);
        self.windows[channel.index()].check(seq)?;
        out.clear();
        out.extend_from_slice(body);
        let len = self
            .open_key
            .open_in_place(
                nonce(self.open_direction, channel, seq),
                Aad::from(header),
                out,
            )
            .map_err(|_| InputCryptoError::OpenFailed)?
            .len();
        out.truncate(len);
        self.windows[channel.index()].mark(seq);
        Ok(Opened {
            channel,
            seq,
            plaintext: out.as_slice(),
        })
    }
}
