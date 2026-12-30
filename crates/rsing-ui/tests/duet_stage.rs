//! The stage of a duet: two voices above each other. Everything is synthetic;
//! what is drawn needs a GPU for its glyphs.

use rsing_format::{parse_song, Song};
use rsing_render::draw::KIND_GRADIENT;
use rsing_render::{create_gpu, DrawList, Gpu, Instance, Rect, TextRenderer, ACCENT};
use rsing_ui::gameplay::{draw_gameplay, GameplayView};
use rsing_ui::lyrics::{draw_lyrics, LyricsScene};
use rsing_ui::show::Show;
use rsing_ui::stage_layout::StageLayout;
use rsing_ui::SongVoice;

const SIZES: [(f32, f32); 6] = [
    (640.0, 360.0),
    (1024.0, 768.0),
    (1280.0, 720.0),
    (1920.0, 1080.0),
    (3440.0, 1440.0),
    (3840.0, 2160.0),
];

/// 125 ms per beat. Part 1 sings at 1-6 and 40-42 s, part 2 at 1-3 and 20-26 s.
/// The first line of part 1 and the second of part 2 need two rows.
fn duet() -> Song {
    let words = |from: usize, word: &str| -> String {
        let note = |i: usize| format!(": {} 2 {} {word} \n", from + 2 * i, i % 7);
        (0..20).map(note).collect()
    };
    parse_song(&format!(
        "#TITLE:Pair\n#ARTIST:Test\n#BPM:120\n#GAP:1000\nP1\n{}- 41\n: 312 16 4 Together\n\
         P2\n: 0 16 -3 Wait\n- 17\n{}- 200\n: 201 8 0 end\nE\n",
        words(0, "wonderful"),
        words(152, "gracefully"),
    ))
}

fn tools() -> Option<(Gpu, TextRenderer)> {
    let gpu = create_gpu();
    if gpu.is_none() {
        eprintln!("no GPU adapter - skipping");
    }
    Some((gpu?, TextRenderer::new()))
}

#[test]
fn the_words_of_each_voice_stay_in_their_own_room() {
    use rsing_library::MotionMode::{Normal, Reduced};
    use rsing_ui::motion::{set_policy, MotionPolicy};
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    let song = duet();
    let voices = SongVoice::all(&song);
    for (w, h) in SIZES {
        for (large, alone) in [(false, false), (true, false), (false, true), (true, true)] {
            let layout = StageLayout::with_voices(2, 2, large, w, h);
            let s = layout.scale;
            for (storey, mode) in [(0, Normal), (1, Normal), (0, Reduced), (1, Reduced)] {
                set_policy(MotionPolicy { mode });
                let (top, bottom) = if alone {
                    // Below the names of the singers.
                    let words = layout.words(storey);
                    (words.y + 32.0 * s, words.bottom() + 2.0 * s)
                } else {
                    let room = layout.storey(storey);
                    (room.panel.bottom(), room.lyrics.bottom() + 6.0 * s)
                };
                let edge = match mode {
                    // Beside a storey stand its singers.
                    Reduced if !alone => layout.margin(storey).right(),
                    // The light that leads to a word begins at the edge.
                    _ => -8.0 * s,
                };
                let (mut cache, mut drawn) = (Default::default(), 0);
                for step in 0..180 {
                    let mut list = DrawList::new();
                    let scene = LyricsScene {
                        lines: &voices[storey].song.lines,
                        bpm: 120.0,
                        gap_ms: 1_000.0,
                        now_ms: f64::from(step) * 250.0,
                        layout: &layout,
                        storey,
                        bar: None,
                        large,
                        alone,
                        over_video: false,
                        rest: 0.0,
                        accent: ACCENT,
                        alpha: 1.0,
                    };
                    draw_lyrics(&mut text, &gpu, &mut list, &mut cache, &scene);
                    drawn += list.items.len();
                    for item in &list.items {
                        let [x, y, width, height] = item.pos_size;
                        let inside = x >= edge - 0.01
                            && x + width <= w - edge + 0.01
                            && y >= top
                            && y + height <= bottom;
                        let at = format!("{w}x{h} {large} {alone} {mode:?} {storey} {step}");
                        assert!(inside, "{at}: {item:?}");
                    }
                }
                assert!(drawn > 1_000);
            }
        }
    }
    set_policy(MotionPolicy::default());
}

/// Lyrics of one storey at one moment, without the glances of light.
fn still_words(
    (gpu, text): (&Gpu, &mut TextRenderer),
    voices: &[SongVoice],
    layout: &StageLayout,
    (storey, large, alone): (usize, bool, bool),
    now_ms: f64,
) -> Vec<Instance> {
    use rsing_ui::motion::{set_policy, MotionPolicy};
    set_policy(MotionPolicy {
        mode: rsing_library::MotionMode::Reduced,
    });
    let mut list = DrawList::new();
    let scene = LyricsScene {
        lines: &voices[storey].song.lines,
        bpm: 120.0,
        gap_ms: 1_000.0,
        now_ms,
        layout,
        storey,
        bar: None,
        large,
        alone,
        over_video: false,
        rest: 0.0,
        accent: ACCENT,
        alpha: 1.0,
    };
    draw_lyrics(text, gpu, &mut list, &mut Default::default(), &scene);
    set_policy(MotionPolicy::default());
    list.items
}

/// A line of two rows stands in the middle of its room, and the dots that count
/// its entry down lead into its first word.
#[test]
fn the_dots_before_an_entry_stand_beside_the_first_row() {
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    // Too long for one row, but not as wide as the storey: that leaves no dots.
    let line = |from: usize| -> String {
        let note = |i: usize| format!(": {} 2 0 wonderful \n", from + 2 * i);
        (0..10).map(note).collect()
    };
    let song = parse_song(&format!(
        "#TITLE:Pair\n#ARTIST:Test\n#BPM:120\n#GAP:1000\nP1\n{}P2\n: 0 16 0 la\n- 17\n{}E\n",
        line(0),
        line(152),
    ));
    let voices = SongVoice::all(&song);
    for (w, h) in [(1280.0, 720.0), (640.0, 360.0), (3840.0, 2160.0)] {
        for (large, alone) in [(false, false), (true, false), (false, true)] {
            let layout = StageLayout::with_voices(2, 2, large, w, h);
            // Two seconds and a half before 1 s and before 20 s.
            for (storey, now_ms) in [(0, -1_500.0), (1, 17_500.0)] {
                let look = (storey, large, alone);
                let items = still_words((&gpu, &mut text), &voices, &layout, look, now_ms);
                // Three dots, and in each one what is left of its second.
                let (words, dots) = items.split_at(items.len() - 6);
                let center = |item: &Instance| item.pos_size[1] + item.pos_size[3] / 2.0;
                let middle = |items: &[&Instance]| {
                    let top = items.iter().map(|i| i.pos_size[1]);
                    let bottom = items.iter().map(|i| i.pos_size[1] + i.pos_size[3]);
                    let (top, bottom) = (top.reduce(f32::min), bottom.reduce(f32::max));
                    (top.unwrap() + bottom.unwrap()) / 2.0
                };
                let glyphs: Vec<&Instance> = words[1..].iter().collect();
                let between = middle(&glyphs);
                let upper = |item: &&Instance| center(item) < between;
                let first: Vec<_> = glyphs.iter().copied().filter(upper).collect();
                assert!(first.len() > 40 && glyphs.len() > first.len() + 40);
                for dot in dots {
                    let [_, _, width, height] = dot.pos_size;
                    let away = (center(dot) - middle(&first)).abs() / layout.scale;
                    let at = format!("{w}x{h} {look:?}: {away}");
                    assert!(width == height && away < 5.0, "{at}");
                }
            }
        }
    }
}

/// The bar below the words shows the progress to those who do not see the
/// change of color. In a small window it was thinner than a pixel.
#[test]
fn the_progress_fills_whole_pixels_in_every_window() {
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    let song = duet();
    let voices = SongVoice::all(&song);
    for (w, h) in SIZES {
        for (large, alone) in [(false, false), (true, false), (false, true)] {
            let layout = StageLayout::with_voices(2, 2, large, w, h);
            for storey in 0..2 {
                let look = (storey, large, alone);
                let items = still_words((&gpu, &mut text), &voices, &layout, look, 2_000.0);
                let bar = |item: &&Instance| item.params[0] == KIND_GRADIENT;
                let bars: Vec<_> = items.iter().filter(bar).collect();
                assert_eq!(bars.len(), 1, "{w}x{h} {look:?}");
                let [_, y, width, height] = bars[0].pos_size;
                let at = format!("{w}x{h} {look:?}: {:?}", bars[0]);
                assert!(y.fract() == 0.0 && height.fract() == 0.0, "{at}");
                assert!(height >= 2.0 && width > 5.0 * height, "{at}");
                assert_eq!(bars[0].color, ACCENT.resolved().0);
            }
        }
    }
}

/// After a pause a number counts down to the place where singing goes on.
/// Without notes it stands between the words of the two voices.
#[test]
fn the_number_of_a_run_up_covers_neither_words_nor_names() {
    use rsing_library::StageView;
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    let song = duet();
    let voices = SongVoice::all(&song);
    let names = ["Maximiliane-Charlotte", "Bartholomew", "Cem", "Dan"].map(String::from);
    let samples = vec![Vec::new(); 4];
    for (w, h) in SIZES {
        for large in [false, true] {
            let ([x, y], size) = StageLayout::with_voices(4, 2, large, w, h).run_up();
            // Both sing, a voice rests, and both come back from a long rest.
            for now_ms in [2_000.0, 5_500.0, 18_500.0, 22_000.0, 40_500.0] {
                let mut items = |goal_ms: Option<f64>| {
                    let view = GameplayView {
                        names: &names,
                        voice_of: &[1, 0, 0, 1],
                        samples: &samples,
                        large_lyrics: large,
                        // No background, which would lie below everything.
                        has_video: true,
                        continues_at_ms: goal_ms,
                        counted_ms: goal_ms.map(|goal| goal - now_ms),
                        ..GameplayView::new(&voices)
                    };
                    let mut list = DrawList::new();
                    let show = &mut Show::new(StageView::Lyrics);
                    draw_gameplay(&mut text, &gpu, &mut list, now_ms, &view, show, w, h);
                    list.items
                };
                let at = format!("{w}x{h} {large} {now_ms}");
                let (without, with) = (items(None), items(Some(now_ms + 1_500.0)));
                let [left, top] = [x, y].map(|center| center - size / 2.0);
                let disc = |item: &Instance| item.pos_size == [left, top, size, size];
                assert!(with.iter().any(disc), "{at}");
                assert!(without.len() > 100, "{at}");
                // Shades cover the whole width.
                for item in without.iter().filter(|item| item.pos_size[2] < w) {
                    let [l, t, wide, high] = item.pos_size;
                    let beside = l >= left + size || l + wide <= left;
                    let apart = t >= top + size || t + high <= top;
                    assert!(beside || apart, "{at}: {item:?}");
                }
            }
        }
    }
}

/// A sung line leaves in the rest of its voice, and a shorter one waits below
/// it. Over a bright video nobody can read words beside the panel.
#[test]
fn a_line_that_leaves_never_stands_beside_its_panel() {
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    let long: String = (0..8)
        .map(|i| format!(": {} 2 0 morning \n", 2 * i))
        .collect();
    let song = parse_song(&format!(
        "#TITLE:Pair\n#ARTIST:Test\n#BPM:120\n#GAP:0\nP1\n{long}- 17\n: 160 8 0 now\n\
         P2\n: 0 200 0 la\nE\n"
    ));
    let voices = SongVoice::all(&song);
    let layout = StageLayout::with_voices(2, 2, false, 1280.0, 720.0);
    let mut cache = Default::default();
    let mut widths = Vec::new();
    // The line is sung after two seconds.
    for step in 0..100 {
        let mut list = DrawList::new();
        let scene = LyricsScene {
            lines: &voices[0].song.lines,
            bpm: 120.0,
            gap_ms: 0.0,
            now_ms: 2_000.0 + f64::from(step) * 25.0,
            layout: &layout,
            storey: 0,
            bar: None,
            large: false,
            alone: false,
            over_video: true,
            rest: 0.0,
            accent: ACCENT,
            alpha: 1.0,
        };
        draw_lyrics(&mut text, &gpu, &mut list, &mut cache, &scene);
        let [x, _, width, _] = list.items[0].pos_size;
        widths.push(width);
        let seen = |item: &&Instance| item.color[3] > 0.0;
        for item in list.items[1..].iter().filter(seen) {
            let [left, _, wide, _] = item.pos_size;
            assert!(left >= x && left + wide <= x + width, "{step}: {item:?}");
        }
    }
    assert!(widths[0] > 700.0 && widths[99] < 200.0, "{widths:?}");
}

/// Whoever sings, both fields stay where they are. The stage empties only when
/// nobody sings for a long time.
#[test]
fn the_fields_stay_in_their_places_until_everybody_rests() {
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    let song = duet();
    let voices = SongVoice::all(&song);
    let names = ["A", "B"].map(String::from);
    let layout = StageLayout::with_voices(2, 2, false, 1280.0, 720.0);
    let mut fields = |now_ms: f64| {
        let view = GameplayView {
            names: &names,
            voice_of: &[0, 1],
            samples: &[Vec::new(), Vec::new()],
            ..GameplayView::new(&voices)
        };
        let mut list = DrawList::new();
        let show = &mut Show::default();
        draw_gameplay(
            &mut text, &gpu, &mut list, now_ms, &view, show, 1280.0, 720.0,
        );
        [0, 1].map(|storey| {
            let Rect { x, y, w, h } = layout.storey(storey).panel;
            list.items.iter().any(|item| item.pos_size == [x, y, w, h])
        })
    };
    // Both sing, each of them rests, and the short rest of everybody at 26 s.
    for now_ms in [2_000.0, 5_500.0, 18_000.0, 22_000.0, 26_050.0, 41_000.0] {
        assert_eq!(fields(now_ms), [true, true], "{now_ms}");
    }
    // Nobody sings from 6 to 20 s and from 27 to 40 s.
    for now_ms in [9_000.0, 14_000.0, 30_000.0, 35_000.0] {
        assert_eq!(fields(now_ms), [false, false], "{now_ms}");
    }
}

/// A single voice has the whole stage, whether it comes from a duet or not.
#[test]
fn the_stage_has_as_many_fields_as_voices_are_sung() {
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    let song = duet();
    let voices = SongVoice::all(&song);
    let names = ["A", "B", "C", "D", "E", "F"].map(String::from);
    for (w, h) in SIZES {
        for voice_of in [
            &[0][..],
            &[1],
            &[0, 0],
            &[0, 1],
            &[1, 0, 1],
            &[1, 1, 1],
            &[0, 0, 0, 1],
            &[1, 0, 1, 0],
            &[1, 0, 1, 0, 1, 0],
            &[0, 0, 0, 0, 0, 0],
        ] {
            let sung = if voice_of.iter().all(|voice| *voice == voice_of[0]) {
                1
            } else {
                2
            };
            let players = voice_of.len();
            let samples = vec![Vec::new(); players];
            let view = GameplayView {
                names: &names[..players],
                samples: &samples,
                voice_of,
                ..GameplayView::new(&voices)
            };
            let mut list = DrawList::new();
            let show = &mut Show::default();
            draw_gameplay(&mut text, &gpu, &mut list, 2_000.0, &view, show, w, h);
            let layout = StageLayout::with_voices(players, sung, false, w, h);
            let count = |storey: usize| {
                let Rect { x, y, w, h } = layout.storey(storey).panel;
                let panel = |item: &&Instance| item.pos_size == [x, y, w, h];
                list.items.iter().filter(panel).count()
            };
            assert!(count(0) > 0, "{voice_of:?} {w}x{h}");
            assert!(count(sung - 1) > 0, "{voice_of:?} {w}x{h}");
        }
    }
}

/// One note sheet per singer: every one of them is drawn once in its place, and
/// no two of them share one.
#[test]
fn every_singer_gets_a_sheet_of_their_own_if_wanted() {
    use rsing_library::SheetMode;
    let Some((gpu, mut text)) = tools() else {
        return;
    };
    let song = duet();
    let voices = SongVoice::all(&song);
    let names = ["A", "B", "C", "D", "E", "F"].map(String::from);
    for (w, h) in SIZES {
        for voice_of in [
            &[0, 0][..],
            &[1, 1, 1],
            &[0, 0, 0, 0],
            &[0, 0, 0, 0, 0],
            &[1, 1, 1, 1, 1, 1],
            &[0, 1, 0],
            &[0, 1, 0, 1, 0, 1],
            &[1, 1, 1, 0, 1, 1],
        ] {
            let count = |voice: usize| voice_of.iter().filter(|v| **v == voice).count();
            let singers = match [count(0), count(1)] {
                [0, only] | [only, 0] => [only, 0],
                both => both,
            };
            let sung = if singers[1] > 0 { 2 } else { 1 };
            let players = voice_of.len();
            let samples = vec![Vec::new(); players];
            let view = GameplayView {
                names: &names[..players],
                samples: &samples,
                voice_of,
                sheet_mode: SheetMode::Own,
                ..GameplayView::new(&voices)
            };
            let mut list = DrawList::new();
            let show = &mut Show::default();
            draw_gameplay(&mut text, &gpu, &mut list, 2_000.0, &view, show, w, h);
            let layout =
                StageLayout::with_voices(players, sung, false, w, h).with_own_sheets(singers);
            for (storey, places) in singers.into_iter().enumerate().take(sung) {
                for place in 0..places {
                    let Rect { x, y, w, h } = layout.field(storey, place).panel;
                    let panel = |item: &&Instance| item.pos_size == [x, y, w, h];
                    let drawn = list.items.iter().filter(panel).count();
                    assert!(drawn > 0, "{voice_of:?} {storey} {place} {w}x{h}");
                }
            }
        }
    }
}
