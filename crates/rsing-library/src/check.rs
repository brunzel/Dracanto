//! Which files of a chart are missing.

use std::path::Path;

use crate::scanner::resolve_name;

/// The files that a chart names and that are not beside it. This blocks, so it
/// belongs on a worker.
pub fn missing_files(chart: &Path) -> Vec<String> {
    let Ok(song) = rsing_format::read_song(chart) else {
        return Vec::new();
    };
    let folder = chart.parent().unwrap_or(Path::new(""));
    let data = song.metadata;
    let names = [
        data.audio,
        data.video,
        data.cover,
        data.background,
        data.instrumental,
        data.vocals,
    ];
    let names = names.into_iter().flatten().filter(|name| !name.is_empty());
    names
        .filter(|name| resolve_name(folder, Some(name)).is_none())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_tells_which_files_it_misses() {
        let folder = tempfile::tempdir().unwrap();
        let chart = folder.path().join("song.txt");
        assert!(missing_files(&chart).is_empty());
        let good = "#TITLE:T\n#ARTIST:A\n#BPM:120\n#MP3:A.mp3\n: 0 4 0 One\nE\n";
        std::fs::write(&chart, good).unwrap();
        std::fs::write(folder.path().join("a.mp3"), "").unwrap();
        assert!(missing_files(&chart).is_empty());
        let bad = good.replace(
            "#BPM",
            "#INSTRUMENTAL:missing.flac\n#VOCALS:missing.ogg\n#COVER:gone.jpg\n#VIDEO:\n#BPM",
        );
        std::fs::write(&chart, bad).unwrap();
        assert_eq!(
            missing_files(&chart),
            ["gone.jpg", "missing.flac", "missing.ogg"]
        );
    }
}
