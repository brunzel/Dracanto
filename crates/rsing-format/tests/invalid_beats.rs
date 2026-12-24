//! Damaged beat values must not reach timing, scoring or the statistics.
use rsing_format::parse_song;

#[test]
fn non_finite_and_extreme_beats_are_ignored_with_a_warning() {
    for relative in ["", "#RELATIVE:YES\n"] {
        for bad in ["1e999", "-1e999", "inf", "-inf", "nan", "NaN", "1e300"] {
            for note in [format!(": {bad} 4 0 bad"), format!(": 0 {bad} 0 bad")] {
                let song = parse_song(&format!(
                    "#BPM:120\n{relative}{note}\n: 0 4 2 good\n- 8\n: 8 4 2 end\n- 12\nE\n"
                ));
                let reported = song
                    .warnings
                    .iter()
                    .filter(|w| w.contains("out-of-range beats"));
                assert_eq!(reported.count(), 1, "{note}: {:?}", song.warnings);
                let notes: Vec<_> = song.lines.iter().flat_map(|l| &l.notes).collect();
                assert_eq!(notes.len(), 2, "{note}");
                assert!(notes
                    .iter()
                    .all(|n| n.start_beat.is_finite() && n.length.is_finite()));
                assert!(song.lines.iter().all(|l| l.end_beat.is_finite()));
            }
        }
    }
}

#[test]
fn extreme_phrase_ends_and_tags_stay_finite() {
    let digits = "9".repeat(400);
    let song = parse_song(&format!(
        "#BPM:inf\n#VIDEOGAP:nan\n#START:1e999\n#PREVIEWSTART:-inf\n: 0 4 0 la\n- {digits}\n- 4\nE\n"
    ));
    assert_eq!(song.metadata.bpm, 0.0);
    assert_eq!(song.metadata.video_gap, 0.0);
    assert_eq!(song.metadata.start_sec, None);
    assert_eq!(song.metadata.preview_start, None);
    assert_eq!(song.lines[0].end_beat, 4.0);
    assert_eq!(song.warnings.len(), 1, "{:?}", song.warnings);
}
