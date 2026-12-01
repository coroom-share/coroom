use rustls::pki_types::{CertificateDer, alg_id};

use coroom_crypto::PUBLIC_KEY_LENGTH;

mod admitted;
mod configs;
mod identity;
mod inspect;
mod provider;
mod trust;
mod verify;

pub(crate) use admitted::Admitted;
pub(crate) use configs::{
    peer_client_config, peer_server_config, server_client_config, server_client_config_with,
};
pub(crate) use identity::IdentityKey;
pub(crate) use inspect::inspecting_client_config;
pub use inspect::{CertificateInspection, InspectedCertificate};
pub use provider::{aes_gcm_accelerated, provider, provider_for};
pub use trust::{ServerTrust, set_platform_roots, set_platform_roots_pem};

pub type PublicKey = [u8; PUBLIC_KEY_LENGTH];

pub(crate) const PEER_SERVER_NAME: &str = "peer.coroom.invalid";

const ED25519_SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

pub fn ed25519_key_from_spki(spki: &[u8]) -> Option<PublicKey> {
    spki.strip_prefix(&ED25519_SPKI_PREFIX)?.try_into().ok()
}

pub fn spki_from_ed25519_key(key: &PublicKey) -> Vec<u8> {
    rustls::sign::public_key_to_spki(&alg_id::ED25519, key).to_vec()
}

pub(crate) fn peer_key_of(connection: &quinn::Connection) -> Option<PublicKey> {
    let identity = connection.peer_identity()?;
    let certs = identity.downcast::<Vec<CertificateDer<'static>>>().ok()?;
    ed25519_key_from_spki(certs.first()?.as_ref())
}

#[cfg(test)]
mod tests;
