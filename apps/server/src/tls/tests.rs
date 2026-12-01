mod handshake;

use std::fs;
use std::path::Path;

use super::pem::generate_self_signed_pem;
use super::{SELF_SIGNED_CERT_FILE, SELF_SIGNED_KEY_FILE, TlsMaterial, certificate_validity};
use crate::ServerError;
use crate::config::{Config, TlsMode};

fn config(data_dir: &Path) -> Config {
    let any = "[::1]:0".parse().expect("address");
    Config::self_signed(any, any, data_dir.to_owned())
}

#[test]
fn self_signed_certificate_is_persisted_and_reused() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let first = TlsMaterial::load(&config(dir.path())).expect("first start");
    assert!(dir.path().join(SELF_SIGNED_CERT_FILE).is_file());
    assert!(dir.path().join(SELF_SIGNED_KEY_FILE).is_file());
    let second = TlsMaterial::load(&config(dir.path())).expect("second start");
    assert_eq!(first.fingerprint, second.fingerprint);
    assert_eq!(first.fingerprint.len(), 64);
    first.quic_server_config().expect("rustls configuration");
}

#[test]
fn half_written_self_signed_material_is_rejected() {
    let dir = tempfile::tempdir().expect("temporary directory");
    fs::write(dir.path().join(SELF_SIGNED_CERT_FILE), b"").expect("file");
    let err = TlsMaterial::load(&config(dir.path())).expect_err("must fail");
    assert!(matches!(err, ServerError::IncompleteSelfSigned(_)));
}

#[test]
fn files_mode_requires_both_paths() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let mut config = config(dir.path());
    config.tls_mode = TlsMode::Files;
    let err = TlsMaterial::load(&config).expect_err("must fail");
    assert!(matches!(
        err,
        ServerError::MissingSetting("COROOM_TLS_CERT")
    ));
}

#[cfg(unix)]
#[test]
fn private_key_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("temporary directory");
    TlsMaterial::load(&config(dir.path())).expect("certificate");
    let mode = fs::metadata(dir.path().join(SELF_SIGNED_KEY_FILE))
        .expect("metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn files_mode_reads_the_operator_pem() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let (material, cert_pem, key_pem) =
        generate_self_signed_pem("coroom.example.com").expect("certificate");
    let (cert, key) = (
        dir.path().join("fullchain.pem"),
        dir.path().join("privkey.pem"),
    );
    fs::write(&cert, cert_pem).expect("cert");
    fs::write(&key, key_pem).expect("key");
    let mut config = config(dir.path());
    config.tls_mode = TlsMode::Files;
    config.tls_cert = Some(cert);
    config.tls_key = Some(key);
    let read = TlsMaterial::load(&config).expect("read");
    assert_eq!(read.fingerprint, material.fingerprint);
    assert_eq!(read.key.secret_der(), material.key.secret_der());
}

#[test]
fn certificate_validity_is_read_from_the_der() {
    let mut params =
        rcgen::CertificateParams::new(vec!["coroom.example.com".to_owned()]).expect("params");
    params.not_before = rcgen::date_time_ymd(2026, 1, 2);
    params.not_after = rcgen::date_time_ymd(2051, 3, 4);
    let key = rcgen::KeyPair::generate().expect("key");
    let cert = params.self_signed(&key).expect("certificate");
    let (not_before, not_after) = certificate_validity(cert.der()).expect("validity");
    assert_eq!(crate::clock::rfc3339(not_before), "2026-01-02T00:00:00Z");
    assert_eq!(crate::clock::rfc3339(not_after), "2051-03-04T00:00:00Z");
    assert_eq!(certificate_validity(b"\x30\x03\x02\x01"), None);
}
