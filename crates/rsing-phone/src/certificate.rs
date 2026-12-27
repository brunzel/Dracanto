//! The certificate for the address of this computer in the local network.
//!
//! No authority signs one for such an address, so the phones show a warning once.
//! The files stay, so that a phone which has accepted the certificate keeps it.

use std::fs;
use std::io::{self, Write};
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::ServerConfig;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// Apple devices refuse certificates that are valid for more than 825 days.
const VALID: Duration = DAY.saturating_mul(800);
const RENEWED_AFTER: Duration = DAY.saturating_mul(700);

/// The cryptography of ring. The usual choice of rustls needs a C compiler and CMake for
/// every system; its advantage, keys that withstand quantum computers, does not matter
/// for pitches in a living room.
#[allow(deprecated)]
pub fn provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// The TLS settings for `address`, with the files in `folder`.
pub fn server_config(folder: &Path, address: IpAddr) -> Result<Arc<ServerConfig>, String> {
    // An IPv6 address has colons, which Windows does not allow in names.
    let name = address.to_string().replace([':', '.'], "-");
    let certificate = folder.join(format!("{name}.crt"));
    let key = folder.join(format!("{name}.key"));
    // Old, damaged and incomplete files are replaced.
    let written = fs::metadata(&certificate).and_then(|file| file.modified());
    let age = written.map(|time| time.elapsed().unwrap_or_default());
    if age.is_ok_and(|age| age < RENEWED_AFTER) {
        if let Ok(config) = read(&certificate, &key) {
            return Ok(config);
        }
    }
    create(folder, &certificate, &key, address).map_err(|error| {
        format!(
            "cannot create a certificate in {}: {error}",
            folder.display()
        )
    })?;
    read(&certificate, &key)
}

fn read(certificate: &Path, key: &Path) -> Result<Arc<ServerConfig>, String> {
    let certificate = CertificateDer::from_pem_file(certificate).map_err(|e| e.to_string())?;
    let key = PrivateKeyDer::from_pem_file(key).map_err(|e| e.to_string())?;
    let provider = Arc::new(provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .and_then(|builder| {
            builder
                .with_no_client_auth()
                .with_single_cert(vec![certificate], key)
        })
        .map_err(|e| e.to_string())?;
    Ok(Arc::new(config))
}

fn create(folder: &Path, certificate: &Path, key: &Path, address: IpAddr) -> io::Result<()> {
    let mut params =
        rcgen::CertificateParams::new(vec![address.to_string()]).map_err(io::Error::other)?;
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "Dracanto");
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let now = rcgen::date_time_ymd(1970, 1, 1) + now.unwrap_or_default();
    // The clock of a phone may be slow.
    params.not_before = now - DAY;
    params.not_after = now + VALID;
    params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
    let pair = rcgen::KeyPair::generate().map_err(io::Error::other)?;
    let signed = params.self_signed(&pair).map_err(io::Error::other)?;
    fs::create_dir_all(folder)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(key)?
        .write_all(pair.serialize_pem().as_bytes())?;
    fs::write(certificate, signed.pem())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_certificate_is_kept_and_a_damaged_one_replaced() {
        let folder = std::env::temp_dir().join(format!("rsing-phone-{}", std::process::id()));
        let address: IpAddr = "192.168.1.20".parse().unwrap();
        let file = folder.join("192-168-1-20.crt");

        server_config(&folder, address).unwrap();
        let first = fs::read(&file).unwrap();
        server_config(&folder, address).unwrap();
        assert_eq!(fs::read(&file).unwrap(), first);

        fs::write(&file, "damaged").unwrap();
        server_config(&folder, address).unwrap();
        assert_ne!(fs::read(&file).unwrap(), b"damaged");
        fs::remove_dir_all(&folder).unwrap();
    }
}
