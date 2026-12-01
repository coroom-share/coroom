use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::identity::{IdentityStore, StoreError, write_secret_file};

pub(crate) const MAGIC: &[u8] = b"coroom-sealed-1\n";

pub(crate) const SALT: &[u8] = b"coroom";

pub(crate) const INFO: &[u8] = b"coroom/portal-secret/seal/v1";

#[derive(Clone)]
pub struct SealKey(Zeroizing<[u8; 32]>);

impl std::fmt::Debug for SealKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SealKey(…)")
    }
}

impl SealKey {
    pub fn derive(secret: &[u8]) -> Result<SealKey, StoreError> {
        if secret.len() < 16 {
            return Err(StoreError::Encoding(
                "the portal secret is too short".to_owned(),
            ));
        }
        let hkdf = hkdf::Hkdf::<Sha256>::new(Some(SALT), secret);
        let mut key = Zeroizing::new([0u8; 32]);
        hkdf.expand(INFO, key.as_mut())
            .map_err(|_| StoreError::Encoding("HKDF could not derive the key".to_owned()))?;
        Ok(SealKey(key))
    }

    fn aead(&self) -> Result<LessSafeKey, StoreError> {
        UnboundKey::new(&AES_256_GCM, self.0.as_ref())
            .map(LessSafeKey::new)
            .map_err(|_| StoreError::Encoding("invalid AES key".to_owned()))
    }

    pub fn seal(&self, label: &str, plaintext: &[u8]) -> Result<Vec<u8>, StoreError> {
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::fill(&mut nonce)
            .map_err(|err| StoreError::Encoding(format!("no randomness: {err}")))?;
        let mut body = plaintext.to_vec();
        self.aead()?
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(label.as_bytes()),
                &mut body,
            )
            .map_err(|_| StoreError::Encoding("could not seal the secret".to_owned()))?;
        let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + body.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn open(&self, label: &str, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, StoreError> {
        let rest = sealed.strip_prefix(MAGIC).ok_or_else(|| {
            StoreError::Encoding("the file is not a coroom sealed secret".to_owned())
        })?;
        if rest.len() < NONCE_LEN + AES_256_GCM.tag_len() {
            return Err(StoreError::Encoding("truncated sealed secret".to_owned()));
        }
        let (nonce, body) = rest.split_at(NONCE_LEN);
        let mut nonce_bytes = [0u8; NONCE_LEN];
        nonce_bytes.copy_from_slice(nonce);
        let mut body = Zeroizing::new(body.to_vec());
        let len = self
            .aead()?
            .open_in_place(
                Nonce::assume_unique_for_key(nonce_bytes),
                Aad::from(label.as_bytes()),
                body.as_mut_slice(),
            )
            .map_err(|_| {
                StoreError::Encoding(
                    "could not open the sealed secret (another portal key?)".to_owned(),
                )
            })?
            .len();
        body.truncate(len);
        Ok(body)
    }
}

#[derive(Debug, Clone)]
pub struct SealedFile {
    path: PathBuf,
    label: String,
    key: SealKey,
}

impl SealedFile {
    pub fn new(path: impl Into<PathBuf>, label: impl Into<String>, key: SealKey) -> Self {
        Self {
            path: path.into(),
            label: label.into(),
            key,
        }
    }

    pub fn identity(dir: impl AsRef<Path>, key: SealKey) -> Self {
        Self::new(dir.as_ref().join("identity.sealed"), "identity", key)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, StoreError> {
        match fs::read(&self.path) {
            Ok(bytes) => self.key.open(&self.label, &bytes).map(Some),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(StoreError::Io {
                path: self.path.clone(),
                source,
            }),
        }
    }

    pub fn save(&self, secret: &[u8]) -> Result<(), StoreError> {
        let sealed = self.key.seal(&self.label, secret)?;
        write_secret_file(&self.path, &sealed)
    }

    pub fn delete(&self) -> Result<(), StoreError> {
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(StoreError::Io {
                path: self.path.clone(),
                source,
            }),
        }
    }
}

impl PartialEq for SealedFile {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.label == other.label
    }
}

impl Eq for SealedFile {}

impl IdentityStore for SealedFile {
    fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, StoreError> {
        SealedFile::load(self)
    }

    fn save(&self, pkcs8_der: &[u8]) -> Result<(), StoreError> {
        SealedFile::save(self, pkcs8_der)
    }
}

#[cfg(test)]
mod tests;
