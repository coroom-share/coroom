use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use zeroize::Zeroizing;

use super::{IdentityStore, StoreError};

#[derive(Debug, Clone)]
pub struct KeyringStore {
    service: String,
    user: String,
}

impl KeyringStore {
    pub const SERVICE: &'static str = "coroom";
    pub const USER: &'static str = "identity";

    pub fn new() -> Self {
        Self::with_entry(Self::SERVICE, Self::USER)
    }

    pub fn with_entry(service: &str, user: &str) -> Self {
        Self {
            service: service.to_owned(),
            user: user.to_owned(),
        }
    }

    pub fn is_available() -> bool {
        keyring::Entry::store_status().is_ok()
    }

    pub fn delete(&self) -> Result<(), StoreError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(StoreError::Keyring(err.to_string())),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, StoreError> {
        keyring::Entry::new(&self.service, &self.user)
            .map_err(|err| StoreError::Keyring(err.to_string()))
    }
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self::new()
    }
}

impl IdentityStore for KeyringStore {
    fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, StoreError> {
        let encoded = match self.entry()?.get_password() {
            Ok(encoded) => Zeroizing::new(encoded),
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(err) => return Err(StoreError::Keyring(err.to_string())),
        };
        let der = BASE64
            .decode(encoded.trim())
            .map_err(|err| StoreError::Encoding(err.to_string()))?;
        Ok(Some(Zeroizing::new(der)))
    }

    fn save(&self, pkcs8_der: &[u8]) -> Result<(), StoreError> {
        let encoded = Zeroizing::new(BASE64.encode(pkcs8_der));
        self.entry()?
            .set_password(&encoded)
            .map_err(|err| StoreError::Keyring(err.to_string()))
    }
}
