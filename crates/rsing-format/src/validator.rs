//! Validation helpers for parsed songs.
//!
//! Returns human-readable warnings; never fails. Deprecated/unknown tags
//! are already handled by the parser, so this focuses on structure.

use crate::model::Song;

pub fn validate(song: &Song) -> Vec<String> {
    let mut warnings = Vec::new();
    let meta = &song.metadata;

    if meta.title.trim().is_empty() {
        warnings.push("missing #TITLE".to_string());
    }
    if meta.artist.trim().is_empty() {
        warnings.push("missing #ARTIST".to_string());
    }
    if meta.bpm <= 0.0 {
        warnings.push("missing or invalid #BPM".to_string());
    }
    match &meta.audio {
        None => warnings.push("missing audio (#AUDIO/#MP3)".to_string()),
        Some(a) if a.is_empty() => warnings.push("missing audio (#AUDIO/#MP3)".to_string()),
        Some(_) => {}
    }
    if song.extra_voices {
        warnings.push("more than two voices".to_string());
    }

    warnings
}
