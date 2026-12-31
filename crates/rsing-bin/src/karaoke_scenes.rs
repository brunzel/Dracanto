//! Exported pictures of Karaoke. The whole program draws them, with songs that are
//! written for it here; see `docs/DEVELOPMENT.md`.
use super::*;
use rsing_ui::karaoke::Queue;
use std::path::Path;

/// 62.5 ms per beat. Every word is held for five beats, and one is between them.
const HEADER: &str = "#BPM:240\n#GAP:0\n#AUDIO:song.wav\n#COVER:cover.png\n";
const WORD: usize = 6;

/// The notes of these lines: beat of the first word and the words.
fn lines(lines: &[(usize, &str)]) -> String {
    let mut chart = String::new();
    for (i, (start, words)) in lines.iter().enumerate() {
        for (at, word) in words.split(' ').enumerate() {
            let space = if at == 0 { "" } else { " " };
            let beat = start + at * WORD;
            chart += &format!(": {beat} {} {} {space}{word}\n", WORD - 1, at % 5);
        }
        if let Some((next, _)) = lines.get(i + 1) {
            chart += &format!("- {}\n", next - 2);
        }
    }
    chart
}

/// Songs whose names start with the scenes that they are for.
fn charts() -> Vec<(&'static str, String)> {
    let solo = lines(&[
        (32, "Paper lanterns on the river"),
        (72, "carry every wish we make"),
        (
            112,
            "and all the words we never dared to say are glowing brighter than the city lights tonight",
        ),
        (220, "Let them go"),
        // Behind a long rest.
        (640, "Morning finds us by the water"),
        (680, "singing it once more"),
    ]);
    let one = lines(&[
        (32, "I left a lantern at your window"),
        (80, "Stay until the morning light"),
        (640, "We will find the shore"),
    ]);
    let two = lines(&[
        (32, "I saw it burning in the rain"),
        (84, "Wait for me beyond the bridge and leave the door open"),
        (640, "We will find the shore"),
    ]);
    let bare = "#TITLE:Harbour Lights\n#ARTIST:Synthetic Tide\n";
    vec![
        (
            "solo",
            format!("#TITLE:Paper Lanterns\n#ARTIST:Canti & the Embers\n{HEADER}#BACKGROUND:background.png\n{solo}E\n"),
        ),
        ("bare", format!("{bare}{HEADER}{solo}E\n")),
        (
            "duet",
            format!("#TITLE:Two Lanterns\n#ARTIST:Canti & the Embers\n#P1:Ember\n#P2:The Northern Lighthouse Choir\n{HEADER}#BACKGROUND:background.png\nP1\n{one}P2\n{two}E\n"),
        ),
    ]
}

/// A minute of silence in stereo, from which the filter can take the voice.
fn sound() -> Vec<u8> {
    let mut wav = crate::tests::silent_wav(120_000);
    // Two channels with 4 bytes per sample of both.
    wav[22] = 2;
    wav[28..32].copy_from_slice(&4_000u32.to_le_bytes());
    wav[32] = 4;
    wav
}

fn write_songs(folder: &Path) {
    let picture = |path: &Path, w: u32, h: u32| {
        let photo = flow_scenes::photo(w, h);
        rsing_render::save_rgba8_png(path, w, h, &photo.rgba).unwrap();
    };
    for (name, chart) in charts() {
        let folder = folder.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("notes.txt"), chart).unwrap();
        std::fs::write(folder.join("song.wav"), sound()).unwrap();
        picture(&folder.join("cover.png"), 600, 600);
        picture(&folder.join("background.png"), 1_920, 1_080);
    }
}

/// Name, song and what is shown of it. The time of the song is in milliseconds.
const SCENES: &[(&str, &str, Shown)] = &[
    ("songs", "solo", Shown::Songs),
    ("title", "solo", Shown::Title(3_200.0)),
    ("title-held", "duet", Shown::Title(2_100.0)),
    ("title-loading", "bare", Shown::Title(250.0)),
    ("entry", "solo", Shown::Song(400.0)),
    ("solo", "solo", Shown::Song(3_300.0)),
    ("solo-small", "solo", Shown::Song(3_300.0)),
    ("solo-next", "solo", Shown::Song(4_430.0)),
    ("long", "solo", Shown::Song(10_600.0)),
    ("long-small", "solo", Shown::Song(10_600.0)),
    ("bare", "bare", Shown::Song(5_800.0)),
    ("rest", "solo", Shown::Song(24_000.0)),
    ("rest-ends", "solo", Shown::Song(37_600.0)),
    ("duet", "duet", Shown::Song(5_900.0)),
    ("duet-small", "duet", Shown::Song(5_900.0)),
    ("duet-long", "duet", Shown::Song(8_100.0)),
    ("pause", "solo", Shown::Pause),
    ("settings", "solo", Shown::Settings),
];

#[derive(Clone, Copy)]
enum Shown {
    Songs,
    /// This time is left.
    Title(f64),
    Song(f64),
    Pause,
    /// The page of the own level of the original vocals, with the song behind it.
    Settings,
}

/// Draw until this is so, because workers read the songs.
fn wait(app: &mut App, mut done: impl FnMut(&mut App) -> bool) {
    let started = std::time::Instant::now();
    while !done(app) {
        assert!(started.elapsed().as_secs() < 30, "nothing happens");
        app.draw();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Let the song stand at this place while the program draws it. Only a song that `runs`
/// offers to skip its break and says how loud the original vocals are.
fn stand_at(app: &mut App, ms: f64, runs: bool) {
    let ahead_ms = if runs { 0.0 } else { 700.0 };
    let Screen::Gameplay(session) = &mut app.screen else {
        panic!("no song");
    };
    if runs {
        session.audio.resume();
    } else {
        session.audio.pause();
    }
    session.audio.seek(ms + ahead_ms);
    session.playback.karaoke_wait_ms = (!runs).then_some(ahead_ms + 5.0);
}

#[test]
#[ignore = "explicit visual acceptance export"]
fn export_karaoke_scenes() {
    let variable = |name: &str| std::env::var(name).ok();
    let out = PathBuf::from(variable("RSING_SCENE_OUTPUT").expect("RSING_SCENE_OUTPUT"));
    let code = variable("RSING_SCENE_LANGUAGE").unwrap_or_else(|| "en".into());
    let theme = variable("RSING_SCENE_THEME");
    let wanted = variable("RSING_SCENE_FILTER");
    let size = variable("RSING_SCENE_SIZES").unwrap_or_else(|| "1280x720".into());
    let (w, h) = size.split_once('x').expect("width x height");
    let [w, h] = [w, h].map(|n| n.parse::<u32>().unwrap());
    let folder = out.join("karaoke-songs");
    write_songs(&folder);
    let songs = rsing_library::scan_library(&folder).songs;
    std::fs::create_dir_all(&out).unwrap();
    let gpu = rsing_render::create_gpu().expect("GPU required for visual acceptance");
    let handles = || Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    };
    for &(name, song, shown) in SCENES {
        if wanted.as_ref().is_some_and(|wanted| !name.contains(wanted)) {
            continue;
        }
        let settings = rsing_library::Settings {
            sound_volume: 0,
            collage_volume: 0,
            language: rsing_library::Language::from_code(&code),
            lyrics_large: !name.ends_with("small"),
            ..Default::default()
        };
        let mut app = App::from_library(songs.clone(), settings, theme_catalog());
        app.settings.theme = theme.clone().unwrap_or(app.settings.theme);
        let (gpu, canvas) = promo_film::offscreen_at(&mut app, handles(), [w, h]);
        let index = (app.game.library.iter())
            .position(|entry| entry.folder.ends_with(song))
            .expect("the song of the scene");
        app.open_karaoke();
        if !matches!(shown, Shown::Songs) {
            app.game.select_song(index);
            app.karaoke.queue = Queue::new(&[index; 12], 2, name != "title-held");
            wait(&mut app, |app| {
                app.game.countdown_ms = 3_000.0;
                app.song_pictures.has_cover() && app.song_audio.is_ready()
            });
        }
        if matches!(shown, Shown::Song(_) | Shown::Pause | Shown::Settings) {
            app.game.countdown_ms = 0.0;
            wait(&mut app, |app| matches!(app.screen, Screen::Gameplay(_)));
        }
        for frame in 0..40 {
            match shown {
                Shown::Songs => {}
                Shown::Title(left) => {
                    app.game.countdown_ms = left;
                    app.counting.pose(2_000.0, None);
                    app.counting.paused = name == "title-held";
                    if name == "title-loading" {
                        app.song_audio.cancel();
                    }
                }
                Shown::Song(ms) => {
                    let runs = name == "rest";
                    if frame == 0 || !runs {
                        stand_at(&mut app, ms, runs);
                    }
                    app.wake_controls();
                }
                Shown::Pause if frame == 0 => {
                    stand_at(&mut app, 10_600.0, false);
                    app.key_down(KeyCode::Escape, None);
                }
                Shown::Settings if frame == 0 => {
                    app.key_down(KeyCode::KeyE, None);
                    app.settings_page
                        .focus(rsing_ui::settings_page::Row::KaraokeVocals);
                }
                Shown::Pause | Shown::Settings => {}
            }
            app.draw();
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        let rgba = rsing_render::readback_rgba8(&gpu, &canvas, w, h);
        let theme = theme.as_deref().map_or(String::new(), |t| format!("-{t}"));
        let file = format!("karaoke-{name}{theme}-{code}-{w}x{h}.png");
        rsing_render::save_rgba8_png(&out.join(file), w, h, &rgba).unwrap();
    }
    std::fs::remove_dir_all(folder).unwrap();
}
