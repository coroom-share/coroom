use ::hpke::{Kem as _, Serializable as _};

use super::keys::{X25519Kem, x25519_private};
use super::x25519_public_key;
use crate::identity::Identity;

#[test]
fn ed25519_to_x25519_conversion_is_consistent() {
    let identity = Identity::generate().unwrap();
    let private = x25519_private(&identity).unwrap();
    let derived = X25519Kem::sk_to_pk(&private).to_bytes();
    assert_eq!(
        derived.as_slice(),
        x25519_public_key(&identity.public_key()).unwrap()
    );
}
