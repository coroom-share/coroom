use openmls::prelude::Ciphersuite;

use crate::identity::PUBLIC_KEY_LENGTH;

mod error;
mod key_package;
mod room;
mod room_state;
mod signer;

pub use error::MlsError;
pub use key_package::KeyPackageBundle;
pub use room::RoomGroup;

pub const CIPHERSUITE: Ciphersuite = Ciphersuite::MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519;

pub const SFRAME_EXPORTER_LABEL: &str = "coroom sframe v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Member {
    pub leaf_index: u32,
    pub public_key: [u8; PUBLIC_KEY_LENGTH],
}

#[derive(Debug, Clone)]
pub struct MembershipChange {
    pub commit: Vec<u8>,
    pub welcome: Option<Vec<u8>>,
    pub epoch: u64,
    pub added: Option<Member>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Processed {
    Commit {
        epoch: u64,
        added: Vec<Member>,
        removed: Vec<u32>,
    },
    Removed {
        epoch: u64,
    },
    Application {
        sender_leaf: u32,
        data: Vec<u8>,
    },
    Own,
}
