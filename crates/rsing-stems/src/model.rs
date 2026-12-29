//! Optional download of a pinned data file. A mirror may change, the model may not.
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

pub const DEFAULT_URL: &str =
    "https://huggingface.co/adefossez/HTDemucs/resolve/main/955717e8.safetensors";
const SIZE: u64 = 84_025_440;
const HASH: &str = "d9fa14133cfcc034a6758923bb3a8ca9f8dfd0b582134643bbf83f72c17576dd";

pub fn valid_url(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() <= 2048
        && !url.contains(['#', '\\'])
        && url.parse::<ureq::http::Uri>().is_ok_and(|uri| {
            uri.host().is_some_and(|s| !s.is_empty())
                && uri.authority().is_some_and(|a| !a.as_str().contains('@'))
        })
}

pub(super) fn verified(hash: &[u8; 32]) -> bool {
    format!("{:x}", sha2::digest::Output::<Sha256>::from(*hash)) == HASH
}

pub fn installed(path: &Path) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut hash = Sha256::new();
    f.metadata().is_ok_and(|m| m.len() == SIZE)
        && io::copy(&mut Read::by_ref(&mut f).take(SIZE + 1), &mut hash).is_ok_and(|n| n == SIZE)
        && verified(&hash.finalize().into())
}

pub fn download(url: &str, path: &Path, progress: impl Fn(u8) -> bool) -> Result<(), String> {
    if !valid_url(url) {
        return Err("invalid HTTPS URL".into());
    }
    // No limit for the whole: a slow line may take its time as long as something arrives.
    const PATIENCE: Option<Duration> = Some(Duration::from_secs(20));
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .https_only(true)
            .timeout_connect(PATIENCE)
            .timeout_recv_response(PATIENCE)
            .timeout_per_read(PATIENCE)
            .build(),
    );
    let mut response = agent.get(url).call().map_err(|_| "HTTPS download failed")?;
    if response.status() != 200 {
        return Err("unexpected HTTP response".into());
    }
    install(response.body_mut().as_reader(), path, progress).map_err(|e| e.to_string())
}

fn install(mut source: impl Read, path: &Path, progress: impl Fn(u8) -> bool) -> io::Result<()> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut tmp = crate::unfinished_file(dir)?;
    let mut buf = vec![0; 65536];
    let mut hash = Sha256::new();
    let mut n = 0;
    while progress((100 * n / SIZE) as u8) {
        let size = source.read(&mut buf)?;
        if size == 0 {
            if n != SIZE || !verified(&hash.finalize().into()) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            tmp.as_file().sync_all()?;
            tmp.persist(path)?;
            return Ok(());
        }
        n += size as u64;
        if n > SIZE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        hash.update(&buf[..size]);
        tmp.write_all(&buf[..size])?;
    }
    Err(io::ErrorKind::Interrupted.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mirrors_are_https_only() {
        assert!(valid_url(DEFAULT_URL));
        assert!(valid_url("https://cdn.example.org/path?a=2"));
        for url in [
            "http://example.org",
            "https://",
            "file:///local",
            "https://user@host/file",
            "https://host/name with spaces",
        ] {
            assert!(!valid_url(url))
        }
    }
    #[test]
    fn incomplete_download_never_replaces_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("model");
        std::fs::write(&path, b"old").unwrap();
        for keep in [false, true] {
            assert!(install(&b"bad"[..], &path, |_| keep).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), b"old");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        }
        assert!(!installed(&path));
    }
    #[test]
    #[ignore = "explicit network test, downloads 84 MB to a temporary directory"]
    fn official_model() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("htdemucs.safetensors");
        download(DEFAULT_URL, &path, |_| true).unwrap();
        assert!(installed(&path));
    }
}
