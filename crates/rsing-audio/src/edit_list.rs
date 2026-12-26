//! Where the sound of an MP4 file begins.
//!
//! AAC encoders put about a thousand samples in front of the music. MP4 files
//! say so in an edit list, which Symphonia reads but does not offer. Only the
//! start matters here; cuts later in the file are not followed.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// More than the index of any song needs.
const LARGEST_MOOV: u64 = 64 << 20;

/// Start of a track, as the first entries of its edit list describe it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Start {
    /// Silence before the track, in units of `1 / movie_timescale` seconds.
    pub silence: u64,
    pub movie_timescale: u32,
    /// What to leave out of the track, in units of its own time base.
    pub skip: u64,
}

/// The start of the track with this index. `None` for files other than MP4 and
/// for tracks that simply start with their first sample.
pub(crate) fn read(path: &Path, track: usize) -> Option<Start> {
    let moov = read_moov(path)?;
    let mvhd = child(&moov, b"mvhd")?;
    let movie_timescale = be_u32(mvhd, if mvhd.first()? == &1 { 20 } else { 12 })?;
    let (_, trak) = boxes(&moov)
        .filter(|(kind, _)| kind == b"trak")
        .nth(track)?;
    let elst = child(child(trak, b"edts")?, b"elst")?;
    let wide = elst.first()? == &1;
    let mut entries = elst.get(8..)?.chunks_exact(if wide { 20 } else { 12 });
    let mut silence = 0u64;
    loop {
        let entry = entries.next()?;
        let (duration, media_time) = if wide {
            (be_u64(entry, 0)?, be_u64(entry, 8)? as i64)
        } else {
            (be_u32(entry, 0)? as u64, be_u32(entry, 4)? as i32 as i64)
        };
        match u64::try_from(media_time) {
            Ok(skip) => {
                return (movie_timescale > 0).then_some(Start {
                    silence,
                    movie_timescale,
                    skip,
                })
            }
            // An entry without media: the track starts later.
            Err(_) => silence = silence.saturating_add(duration),
        }
    }
}

/// Content of the `moov` box, which holds everything but the media itself.
fn read_moov(path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let mut at = 0;
    while at < length {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut head = Vec::with_capacity(16);
        file.by_ref().take(16).read_to_end(&mut head).ok()?;
        let (kind, header, size) = box_header(&head, length - at)?;
        if at == 0 && &kind != b"ftyp" {
            return None;
        }
        if &kind == b"moov" {
            let mut content = vec![0; (size <= LARGEST_MOOV).then_some(size - header)? as usize];
            file.seek(SeekFrom::Start(at + header)).ok()?;
            file.read_exact(&mut content).ok()?;
            return Some(content);
        }
        at += size;
    }
    None
}

/// Type, header length and total length of a box that has `available` bytes.
fn box_header(bytes: &[u8], available: u64) -> Option<([u8; 4], u64, u64)> {
    let kind = bytes.get(4..8)?.try_into().ok()?;
    let (header, size) = match be_u32(bytes, 0)? {
        // The last box may leave its size open.
        0 => (8, available),
        1 => (16, be_u64(bytes, 8)?),
        size => (8, size as u64),
    };
    (header..=available)
        .contains(&size)
        .then_some((kind, header, size))
}

fn boxes(mut bytes: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let (kind, header, size) = box_header(bytes, bytes.len() as u64)?;
        let (this, rest) = bytes.split_at(size as usize);
        bytes = rest;
        Some((kind, &this[header as usize..]))
    })
}

fn child<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(bytes).find(|(k, _)| k == kind).map(|(_, body)| body)
}

fn be_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at + 4)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

fn be_u64(bytes: &[u8], at: usize) -> Option<u64> {
    let bytes = bytes.get(at..at + 8)?;
    Some(u64::from_be_bytes(bytes.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let size = (body.len() as u32 + 8).to_be_bytes();
        [&size, &kind[..], body].concat()
    }

    fn mvhd(timescale: u32) -> Vec<u8> {
        atom(b"mvhd", &[&[0; 12], &timescale.to_be_bytes()[..]].concat())
    }

    /// A track with this edit list, in the short or the wide form.
    fn trak(entries: &[(u64, i64)], wide: bool) -> Vec<u8> {
        let mut elst = vec![wide as u8, 0, 0, 0];
        elst.extend((entries.len() as u32).to_be_bytes());
        for (duration, media_time) in entries {
            if wide {
                elst.extend(duration.to_be_bytes());
                elst.extend(media_time.to_be_bytes());
            } else {
                elst.extend((*duration as u32).to_be_bytes());
                elst.extend((*media_time as i32).to_be_bytes());
            }
            elst.extend([0, 1, 0, 0]);
        }
        let edts = atom(b"edts", &atom(b"elst", &elst));
        atom(b"trak", &[atom(b"tkhd", &[0; 84]), edts].concat())
    }

    fn start_of(name: &str, file: &[u8], track: usize) -> Option<Start> {
        let path = std::env::temp_dir().join(format!("rsing-edit-{}-{name}", std::process::id()));
        std::fs::write(&path, file).unwrap();
        let start = read(&path, track);
        std::fs::remove_file(&path).unwrap();
        start
    }

    #[test]
    fn the_first_edit_with_media_decides() {
        let start = |silence, skip| {
            Some(Start {
                silence,
                movie_timescale: 1000,
                skip,
            })
        };
        for wide in [false, true] {
            let tracks = [
                trak(&[(3000, 0)], wide),
                trak(&[(3000, 1024)], wide),
                trak(&[(400, -1), (100, -1), (3000, 2112), (10, 0)], wide),
                trak(&[(400, -1)], wide),
                atom(b"trak", &atom(b"tkhd", &[0; 84])),
            ]
            .concat();
            let moov = atom(b"moov", &[mvhd(1000), tracks].concat());
            let file = [atom(b"ftyp", b"M4A "), atom(b"mdat", &[7; 99]), moov].concat();
            let expected = [
                start(0, 0),
                start(0, 1024),
                start(500, 2112),
                None,
                None,
                None,
            ];
            for (track, expected) in expected.into_iter().enumerate() {
                let name = format!("tracks-{wide}");
                assert_eq!(start_of(&name, &file, track), expected, "{wide} {track}");
            }
        }
    }

    #[test]
    fn sizes_of_64_bits_and_open_sizes_are_followed() {
        let mut mdat = [&1u32.to_be_bytes(), &b"mdat"[..], &24u64.to_be_bytes()].concat();
        mdat.extend([7; 8]);
        let mut moov = atom(b"moov", &[mvhd(1000), trak(&[(9, 5)], false)].concat());
        moov[..4].fill(0);
        let file = [atom(b"ftyp", b"M4A "), mdat, moov].concat();
        assert_eq!(start_of("sizes", &file, 0).unwrap().skip, 5);
    }

    #[test]
    fn damaged_and_foreign_files_have_no_edit_list() {
        let moov = atom(b"moov", &[mvhd(1000), trak(&[(9, 5)], false)].concat());
        let file = [atom(b"ftyp", b"M4A "), moov.clone()].concat();
        assert!(start_of("whole", &file, 0).is_some());
        for cut in 0..file.len() {
            assert_eq!(start_of("cut", &file[..cut], 0), None, "cut at {cut}");
        }
        assert_eq!(start_of("no-ftyp", &moov, 0), None);
        let still = [atom(b"ftyp", b"M4A "), mvhd(0)].concat();
        assert_eq!(start_of("no-moov", &still, 0), None);
        let zero = atom(b"moov", &[mvhd(0), trak(&[(9, 5)], false)].concat());
        let zero = [atom(b"ftyp", b"M4A "), zero].concat();
        assert_eq!(start_of("no-timescale", &zero, 0), None);
    }
}
