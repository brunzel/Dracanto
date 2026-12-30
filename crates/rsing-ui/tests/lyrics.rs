//! Lyrics model tests.

use rsing_format::parse_song;
use rsing_ui::{build_line_lyric, current_line_index, entry_cue};

#[test]
fn trailing_word_spaces_reach_display_and_unicode_highlight_ranges() {
    let song = rsing_format::parse_song(
        "#BPM:120\n#GAP:800\n: 0 2 0 Grü\n: 2 2 0 ße \n: 4 4 2 ~\n: 8 2 0 an \n: 10 2 0 euch\nE",
    );
    let (lyric, highlights) = build_line_lyric(&song.lines[0], 120.0, 800.0, false);
    assert_eq!(lyric, "Grüße an euch");
    assert_eq!(lyric, song.lines[0].lyric());
    let syllables: Vec<String> = highlights
        .iter()
        .map(|h| {
            lyric
                .chars()
                .skip(h.char_start)
                .take(h.char_end - h.char_start)
                .collect()
        })
        .collect();
    assert_eq!(syllables, ["Grü", "ße", "an", "euch"]);
    assert_eq!(highlights[1].end_ms, 1800.0);
    assert_eq!(highlights[2].start_ms, 1800.0);
}

const TXT: &str = "\
#TITLE:T
#ARTIST:A
#BPM:120
#GAP:0
: 0 4 12 la
: 4 4 14 ~
: 8 4 16 la
- 12
: 12 4 10 next
: 16 4 12 line
- 20
E
";

#[test]
fn line_lyric_and_ranges() {
    let song = parse_song(TXT);
    let line = &song.lines[0];
    let (lyric, highlights) = build_line_lyric(line, 120.0, 0.0, false);
    // BPM 120 -> 125 ms/beat (bpm*4). The "~" melisma merges into the previous
    // syllable's window (no own text): la(0..4) holds through (4..8).
    assert_eq!(lyric, "lala");
    assert_eq!(highlights.len(), 2);
    assert_eq!((highlights[0].char_start, highlights[0].char_end), (0, 2));
    assert_eq!((highlights[1].char_start, highlights[1].char_end), (2, 4));
    assert!((highlights[0].start_ms - 0.0).abs() < 1e-9);
    assert!((highlights[0].end_ms - 1000.0).abs() < 1e-9);
    assert!((highlights[1].start_ms - 1000.0).abs() < 1e-9);
    assert!((highlights[1].end_ms - 1500.0).abs() < 1e-9);
}

/// Every held note has its tilde behind the syllable, with a color of its own.
#[test]
fn tildes_stand_behind_the_syllable_that_is_held() {
    let song = parse_song(
        "#BPM:120\n#GAP:0\n: 0 4 0 my \n: 4 2 2 ~\n* 6 2 4 ~\n: 8 4 0 hea\n: 12 2 2 ~ven\n: 14 2 0 lo~\nE",
    );
    let line = &song.lines[0];
    let cut = |lyric: &str, highlights: &[rsing_ui::lyrics::NoteHighlight]| -> Vec<String> {
        let part = |h: &rsing_ui::lyrics::NoteHighlight| {
            let of = lyric.chars().skip(h.char_start);
            of.take(h.char_end - h.char_start).collect()
        };
        highlights.iter().map(part).collect()
    };
    let (lyric, highlights) = build_line_lyric(line, 120.0, 0.0, true);
    assert_eq!(lyric, "my~~ hea~venlo~");
    let syllables = cut(&lyric, &highlights);
    assert_eq!(syllables, ["my", "~", "~", "hea", "~ven", "lo~"]);
    let times: Vec<_> = highlights.iter().map(|h| (h.start_ms, h.end_ms)).collect();
    let expected = [(0.0, 500.0), (500.0, 750.0), (750.0, 1_000.0)];
    assert_eq!(times[..3], expected);
    let golden: Vec<_> = highlights.iter().map(|h| h.golden).collect();
    assert_eq!(golden, [false, false, true, false, false, false]);

    // Without them everything is as if the file had none.
    let (lyric, highlights) = build_line_lyric(line, 120.0, 0.0, false);
    assert_eq!(
        (lyric.as_str(), lyric.clone()),
        ("my heavenlo", line.lyric())
    );
    assert_eq!(cut(&lyric, &highlights), ["my", "hea", "ven", "lo"]);
    assert_eq!(
        (highlights[0].end_ms, highlights[0].golden),
        (1_000.0, true)
    );

    // A line can begin with a held note.
    let song = parse_song("#BPM:120\n: 0 4 0 ~\n: 4 4 0  oh\nE");
    let text = |tildes| build_line_lyric(&song.lines[0], 120.0, 0.0, tildes).0;
    assert_eq!((text(true).as_str(), text(false).trim()), ("~ oh", "oh"));
}

#[test]
fn progress_and_line_window() {
    let song = parse_song(TXT);
    let (_, highlights) = build_line_lyric(&song.lines[0], 120.0, 0.0, false);
    let progress = |ms| [0, 1].map(|i| highlights[i].progress_at(ms));
    // The melisma extends the first syllable to 0..1000 ms; the second one
    // lasts from 1000 to 1500 ms.
    assert_eq!(progress(-10.0), [0.0, 0.0]);
    assert_eq!(progress(500.0), [0.5, 0.0]);
    assert_eq!(progress(1100.0), [1.0, 0.2]);
    assert_eq!(progress(1500.0), [1.0, 1.0]);

    // With no rest the second line becomes current exactly at its onset.
    assert_eq!(current_line_index(&song.lines, 120.0, 0.0, 1499.0), 0);
    assert_eq!(current_line_index(&song.lines, 120.0, 0.0, 1500.0), 1);
    // Before the first line: still line 0 (pre-roll).
    assert_eq!(current_line_index(&song.lines, 120.0, 0.0, -500.0), 0);
}

#[test]
fn a_rest_shows_the_next_line_without_starting_the_highlight() {
    let song = parse_song(
        "#BPM:120\n#GAP:800\n: 0 4 0 hold\n: 4 4 2 ~\n- 11\n: 12 4 1 next\n- 16\n: 20 4 0 last\nE",
    );
    // The held note ends at 1800 ms. The next starts at 2300 ms.
    let index = |ms| current_line_index(&song.lines, 120.0, 800.0, ms);
    assert_eq!(index(2049.0), 0);
    assert_eq!(index(2050.0), 1);
    let (lyric, highlights) = build_line_lyric(&song.lines[1], 120.0, 800.0, false);
    assert_eq!(lyric, "next");
    assert_eq!(highlights[0].progress_at(2050.0), 0.0);
    assert_eq!(highlights[0].progress_at(2550.0), 0.5);
}

#[test]
fn long_rest_limits_the_lead_and_keeps_the_last_line() {
    let song = parse_song("#BPM:240\n: 0 8 0 start\n- 8\n: 160 8 0 end\nE");
    let index = |ms| current_line_index(&song.lines, 240.0, 0.0, ms);
    assert_eq!(index(6999.0), 0);
    assert_eq!(index(7000.0), 1);
    assert_eq!(index(15000.0), 1);
}

#[test]
fn the_entry_is_counted_down_after_the_intro_and_long_rests_only() {
    // Lines at 5000-5500, 7500-8000 (short rest) and 14000-14500 ms (long).
    let song = parse_song("#BPM:240\n#GAP:5000\n: 0 8 0 a\n- 8\n: 40 8 0 b\n- 48\n: 144 8 0 c\nE");
    let cue = |ms| entry_cue(&song.lines, 240.0, 5000.0, ms);
    assert_eq!(cue(1999.0), None);
    assert_eq!(cue(2000.0), Some(3000.0));
    assert_eq!(cue(4999.0), Some(1.0));
    assert_eq!(cue(5000.0), None);
    assert_eq!(cue(7000.0), None, "two seconds of rest need no countdown");
    assert_eq!(cue(10999.0), None);
    assert_eq!(cue(12500.0), Some(1500.0));
    assert_eq!(cue(14000.0), None);
    assert_eq!(entry_cue(&[], 240.0, 0.0, 0.0), None);
}

#[test]
fn gap_shifts_everything() {
    let song = parse_song(TXT);
    let (lyric, highlights) = build_line_lyric(&song.lines[0], 120.0, 800.0, false);
    assert_eq!(lyric, "lala");
    assert!((highlights[0].start_ms - 800.0).abs() < 1e-9);
}

#[test]
fn a_song_without_lines_has_no_current_line() {
    assert_eq!(current_line_index(&[], 120.0, 0.0, 0.0), -1);
}

#[test]
fn unsung_current_lyrics_are_bright_on_midnight_scrim() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let song = parse_song(TXT);
    rsing_render::set_active_palette(rsing_render::palette_for("midnight", "gameplay"));
    let mut text = rsing_render::TextRenderer::new();
    let mut list = rsing_render::DrawList::new();
    let layout = rsing_ui::stage_layout::StageLayout::new(1, false, 1280.0, 720.0);
    rsing_ui::lyrics::draw_lyrics(
        &mut text,
        &gpu,
        &mut list,
        &mut Default::default(),
        &rsing_ui::lyrics::LyricsScene {
            lines: &song.lines,
            bpm: song.metadata.bpm,
            gap_ms: song.metadata.gap_ms as f64,
            now_ms: 100.0,
            layout: &layout,
            storey: 0,
            bar: None,
            large: false,
            alone: false,
            over_video: false,
            rest: 0.0,
            accent: rsing_render::ACCENT,
            alpha: 1.0,
        },
    );

    let (texture, view) = rsing_render::offscreen_target(&gpu.device, 1280, 720);
    let target = rsing_render::Target {
        view: &view,
        width: 1280,
        height: 720,
    };
    text.atlas.prepare(&gpu.device, &gpu.queue);
    let mut renderer = rsing_render::Renderer::new(rsing_render::Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    renderer.render(&mut text.atlas, &target, Some(rsing_render::BG), &list);
    let image = rsing_render::readback_rgba8(&gpu, &texture, 1280, 720);
    let bright_unsung = image
        .chunks_exact(4)
        .filter(|pixel| pixel[0] > 215 && pixel[1] > 210 && pixel[2] > 200)
        .count();
    rsing_render::set_active_palette(rsing_render::palette_for("warm_sand", "gameplay"));
    assert!(bright_unsung > 100, "bright unsung pixels: {bright_unsung}");
}

/// Everything that is drawn for a line in the middle of its free syllable.
fn drawn(look: rsing_ui::lyric_look::LyricLook) -> Option<Vec<rsing_render::Instance>> {
    let gpu = rsing_render::create_gpu()?;
    let song = parse_song("#BPM:120\n#GAP:0\n: 0 4 0 La\nF 4 4 0  free\n* 8 4 7  gold\n- 12\nE");
    let layout = rsing_ui::stage_layout::StageLayout::new(1, false, 1280.0, 720.0);
    let mut list = rsing_render::DrawList::new();
    let mut cache = rsing_ui::lyrics::LyricsCache::default();
    cache.set_look(look);
    let scene = rsing_ui::lyrics::LyricsScene {
        lines: &song.lines,
        bpm: 120.0,
        gap_ms: 0.0,
        now_ms: 750.0,
        layout: &layout,
        storey: 0,
        bar: None,
        large: false,
        alone: false,
        over_video: false,
        rest: 0.0,
        accent: rsing_render::ACCENT,
        alpha: 1.0,
    };
    let mut text = rsing_render::TextRenderer::new();
    rsing_ui::lyrics::draw_lyrics(&mut text, &gpu, &mut list, &mut cache, &scene);
    Some(list.items)
}

#[test]
fn free_words_lean_and_every_effect_looks_different() {
    use rsing_library::{LyricEffect, NoteNames};
    use rsing_ui::lyric_look::LyricLook;
    let look = |effect| LyricLook {
        effect,
        ..Default::default()
    };
    let Some(slide) = drawn(look(LyricEffect::Slide)) else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let leaning = |items: &[rsing_render::Instance]| {
        let text = items
            .iter()
            .filter(|i| i.params[0] == rsing_render::draw::KIND_TEXT);
        let (free, upright): (Vec<&rsing_render::Instance>, Vec<_>) =
            text.partition(|i| i.params[1] != 0.0 || i.params[2] != 0.0);
        (free.len(), upright.len())
    };
    let (free, upright) = leaning(&slide);
    assert!(free > 0 && upright > 0);
    let mut seen = vec![format!("{slide:?}")];
    for effect in [LyricEffect::Simple, LyricEffect::Zoom, LyricEffect::Ball] {
        let items = drawn(look(effect)).unwrap();
        assert!(leaning(&items).0 > 0, "{effect:?}");
        seen.push(format!("{items:?}"));
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 4);

    let plain = LyricLook {
        golden: false,
        ..Default::default()
    };
    assert_eq!(drawn(plain).unwrap().len(), slide.len() - 1, "no gold line");
    let named = LyricLook {
        names: NoteNames::European,
        ..Default::default()
    };
    let (free, _) = leaning(&drawn(named).unwrap());
    assert!(free > 0, "free words keep their text");
}
