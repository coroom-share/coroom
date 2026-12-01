use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use rustls::pki_types::CertificateDer;
use rustls::pki_types::PrivateKeyDer;
use rustls::pki_types::pem::PemObject;

use coroom_transport::crypto::sha256_fingerprint;

use super::{SELF_SIGNED_CERT_FILE, SELF_SIGNED_KEY_FILE, TlsMaterial};
use crate::ServerError;

pub(super) fn generate_self_signed_pem(
    public_host: &str,
) -> Result<(TlsMaterial, String, String), ServerError> {
    let mut names = vec![public_host.to_owned()];
    if public_host != "localhost" {
        names.push("localhost".to_owned());
    }
    let generated = rcgen::generate_simple_self_signed(names)
        .map_err(|err| ServerError::Tls(format!("could not generate the certificate: {err}")))?;
    let cert = generated.cert.der().clone();
    let key = PrivateKeyDer::try_from(generated.signing_key.serialize_der())
        .map_err(|err| ServerError::Tls(err.to_owned()))?;
    let material = TlsMaterial {
        fingerprint: sha256_fingerprint(&cert),
        certs: vec![cert],
        key,
    };
    Ok((
        material,
        generated.cert.pem(),
        generated.signing_key.serialize_pem(),
    ))
}

pub(super) fn load_or_generate_self_signed(
    data_dir: &Path,
    public_host: &str,
) -> Result<TlsMaterial, ServerError> {
    let cert_path = data_dir.join(SELF_SIGNED_CERT_FILE);
    let key_path = data_dir.join(SELF_SIGNED_KEY_FILE);
    match (cert_path.exists(), key_path.exists()) {
        (true, true) => return read_pem(&cert_path, &key_path),
        (false, false) => {}
        (true, false) => return Err(ServerError::IncompleteSelfSigned(key_path)),
        (false, true) => return Err(ServerError::IncompleteSelfSigned(cert_path)),
    }
    let (material, cert_pem, key_pem) = generate_self_signed_pem(public_host)?;
    fs::create_dir_all(data_dir).map_err(|err| ServerError::io("create", data_dir, err))?;
    write_file(&cert_path, cert_pem.as_bytes(), false)?;
    write_file(&key_path, key_pem.as_bytes(), true)?;
    Ok(material)
}

pub fn read_pem(cert_path: &Path, key_path: &Path) -> Result<TlsMaterial, ServerError> {
    let certs = CertificateDer::pem_file_iter(cert_path)
        .and_then(|iter| iter.collect::<Result<Vec<_>, _>>())
        .map_err(|err| ServerError::Pem(cert_path.to_owned(), err.to_string()))?;
    let leaf = certs
        .first()
        .ok_or_else(|| ServerError::Pem(cert_path.to_owned(), "no certificates".to_owned()))?;
    let fingerprint = sha256_fingerprint(leaf);
    let key = PrivateKeyDer::from_pem_file(key_path)
        .map_err(|err| ServerError::Pem(key_path.to_owned(), err.to_string()))?;
    Ok(TlsMaterial {
        certs,
        key,
        fingerprint,
    })
}

fn write_file(path: &Path, contents: &[u8], secret: bool) -> Result<(), ServerError> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if secret {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = secret;
    let mut file = options
        .open(path)
        .map_err(|err| ServerError::io("create", path, err))?;
    file.write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|err| ServerError::io("write", path, err))
}

pub fn self_signed_cert_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SELF_SIGNED_CERT_FILE)
}
