//! Only complete files become visible. Keys include the decoded mix, its gain,
//! the model and the sample layout. Cache failures never stop separation.
use crate::Request;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

const BUDGET: u64 = 2 * 1024 * 1024 * 1024;
const SUFFIX: &str = ".rsing-backing";

pub fn path(job: &Request, model_hash: &[u8]) -> PathBuf {
    let mut hash = Sha256::new();
    hash.update(b"dracanto-backing-v1");
    hash.update(model_hash);
    hash.update(job.mix.sample_rate.to_le_bytes());
    hash.update([job.mix.channels as u8]);
    for block in job.mix.samples.chunks(16384) {
        hash.update(bytemuck::cast_slice::<f32, u8>(block));
    }
    job.cache.join(format!("{:x}{SUFFIX}", hash.finalize()))
}

pub fn restore(job: &Request, path: &Path) -> bool {
    let Ok(f) = File::open(path) else {
        return false;
    };
    let size = job.mix.samples.len() * 4;
    if f.metadata().map_or(true, |m| m.len() != size as u64 + 32) {
        return false;
    }
    let mut f = BufReader::new(f);
    let mut buf = vec![0u8; 65536];
    let mut hash = Sha256::new();
    let mut remaining = size;
    while remaining > 0 {
        let n = remaining.min(buf.len());
        if f.read_exact(&mut buf[..n]).is_err() {
            return false;
        }
        hash.update(&buf[..n]);
        remaining -= n;
    }
    let mut expected = [0; 32];
    if f.read_exact(&mut expected).is_err() || hash.finalize()[..] != expected {
        return false;
    }
    use std::io::Seek;
    if f.rewind().is_err() {
        return false;
    }
    for block in job.mix.samples.chunks(job.block_len()) {
        let mut data = vec![0f32; block.len()];
        if f.read_exact(bytemuck::cast_slice_mut(&mut data)).is_err() || !job.publish(data, None) {
            return false;
        }
    }
    true
}

pub struct Writer {
    stream: BufWriter<NamedTempFile>,
    hash: Sha256,
    path: PathBuf,
}

impl Writer {
    pub fn new(path: PathBuf) -> Option<Self> {
        let dir = path.parent()?;
        fs::create_dir_all(dir).ok()?;
        let temp = NamedTempFile::new_in(dir).ok()?;
        Some(Self {
            stream: BufWriter::new(temp),
            hash: Sha256::new(),
            path,
        })
    }
    pub fn push(&mut self, data: &[f32]) -> std::io::Result<()> {
        let bytes = bytemuck::cast_slice(data);
        self.hash.update(bytes);
        self.stream.write_all(bytes)
    }
    pub fn finish(mut self) -> std::io::Result<()> {
        self.stream.write_all(&self.hash.finalize())?;
        self.stream.into_inner()?.persist(&self.path)?;
        if let Some(dir) = self.path.parent() {
            prune(dir, BUDGET)
        }
        Ok(())
    }
}

fn prune(dir: &Path, budget: u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|f| {
            let name = f.file_name();
            let key = name.to_str()?.strip_suffix(SUFFIX)?;
            if key.len() != 64
                || !key.bytes().all(|c| c.is_ascii_hexdigit())
                || !f.file_type().ok()?.is_file()
            {
                return None;
            }
            let meta = f.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), f.path()))
        })
        .collect();
    files.sort_unstable();
    let mut total = 0;
    for (_, size, path) in files.into_iter().rev() {
        total += size;
        if total > budget {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_own_entries_expire() {
        let dir = tempfile::tempdir().unwrap();
        let owned = dir.path().join(format!("{}{SUFFIX}", "a".repeat(64)));
        let other = dir.path().join("song.rsing-backing");
        for p in [&owned, &other] {
            fs::write(p, b"data").unwrap();
        }
        prune(dir.path(), 0);
        assert!(other.exists() && !owned.exists());
    }
}
