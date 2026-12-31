//! Synthetic songs, history and covers for pictures of the song selection.

use super::song_select::{draw_song_select, Browsing, SongSelectCardLayer, SongSelectView};
use super::*;
use rsing_library::stats::{BestResult, SongHistory, SongPast};
use rsing_library::{Settings, SongIndexEntry, SongSort};
use rsing_ui::{Group, ListContext, SongSelectState};

pub(super) const SCENES: &[&str] = &[
    "songs",
    "songs-empty",
    "songs-scanning",
    "songs-loading",
    "songs-medley",
    "songs-medley-full",
    "songs-medley-empty",
    "songs-lyrics",
    "songs-title",
    "songs-artist",
    "songs-letter",
    "songs-facts",
    "songs-facts-tags",
    "songs-facts-words",
    "songs-medley-facts",
    "songs-artists",
    "songs-long-search",
    "songs-no-match",
    "songs-favourite",
    "songs-playlist-long-name",
    "songs-playlist-group",
    "songs-playlists-many",
    "songs-playback",
    "songs-playback-video",
    "songs-first-time",
    "songs-most-sung",
    "songs-fast",
    "songs-fast-year",
    "songs-long-names",
    "songs-folder-first",
    "songs-folder-middle",
    "songs-folder-last",
    "songs-duet",
    "songs-duet-one-record",
    "songs-duet-long-names",
    "songs-duet-group",
    "songs-leaders",
    "songs-leaders-five",
    "songs-no-difficulty",
    "songs-panel-menu",
    "songs-panel-menu-end",
    "songs-panel-ranking",
    "songs-panel-ranking-duet",
    "songs-panel-ranking-empty",
    "songs-panel-erase",
    "songs-panel-erase-question",
    "songs-panel-playlists",
    "songs-panel-playlist",
    "songs-panel-name",
    "songs-panel-folders",
    "songs-panel-skipped",
    "songs-panel-files",
    "songs-panel-ultrastar",
    "songs-panel-ultrastar-plan",
    "songs-panel-ultrastar-exported",
    "songs-panel-save",
];

const DAY: i64 = 86_400;
const NOW: i64 = 1_000 * DAY;

/// Everything the screen reads, with songs of all kinds.
pub(super) struct Fixture {
    pub library: Vec<SongIndexEntry>,
    pub settings: Settings,
    pub history: SongHistory,
    pub covers: covers::Covers,
}

impl Fixture {
    pub fn new(gpu: &Gpu, songs: usize) -> Self {
        let titles = [
            "Dragonlight",
            "Velvet Sunset",
            "Pixel Parade",
            "Paper Planets",
            "Winter Signal",
            "Little Lanterns",
            "Zero Gravity",
        ];
        let artists = [
            "Canti & the Embers",
            "The Paper Tailors",
            "Seven Teaspoons",
            "Orbit Avenue",
            "Old Ferry Choir",
            "Velvet Teapots",
            "The Sleepy Lampposts",
        ];
        let folders = [
            "70s",
            "80s",
            "90s",
            "Children",
            "Film Music",
            "Folk",
            "Oldies",
            "Pop",
            "Rock",
        ];
        let genres = ["Synth-Pop", "Rock", "", "Ballad"];
        let text = "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:120\n: 0 4 0 We\n: 4 4 2  light\n: 8 6 2  up\n* 14 6 5  the\n: 20 4 4  midnight\n: 24 4 2  sky\n- 28\n: 30 4 2 Let\n: 34 4 3  it\n: 38 4 4  shine\nE\n";
        let song = rsing_format::parse_song(text);
        let mut covers = covers::Covers::new();
        let mut history = SongHistory::default();
        let mut settings = Settings {
            player_ids: vec![Some("alex".into())],
            ..Default::default()
        };
        let library = (0..songs)
            .map(|i| {
                let mut metadata = song.metadata.clone();
                metadata.year = (i % 6 != 4).then_some(1971 + (i * 5 % 52) as i64);
                metadata.genre = Some(genres[i % 4])
                    .filter(|genre| !genre.is_empty())
                    .map(|genre| vec![genre.to_string()])
                    .unwrap_or_default();
                metadata.language = vec!["English".into()];
                let round = i / titles.len();
                let cover = PathBuf::from(format!("synthetic-cover-{i}.png"));
                covers.set(cover.clone(), picture(gpu, i));
                let key = format!("song {i}");
                if i % 3 != 2 {
                    history.insert(key.clone(), past(i));
                }
                if i % 4 == 0 {
                    settings.favourites.insert(key.clone());
                }
                SongIndexEntry {
                    medley: Some(rsing_format::medley::Medley {
                        start_beat: 16.0,
                        end_beat: 496.0,
                        automatic: true,
                    }),
                    title: match round {
                        0 => titles[i % 7].to_string(),
                        _ => format!("{} {}", titles[i % 7], round + 1),
                    },
                    artist: artists[(i * 3 + round) % 7].into(),
                    lyrics: rsing_library::search::SearchText::from_song(&song),
                    txt_path: format!("synthetic-{i}.txt").into(),
                    folder: ".".into(),
                    metadata,
                    category: folders[i % folders.len()].into(),
                    audio: None,
                    video: None,
                    // Some songs have no picture.
                    cover: (i % 7 != 5).then_some(cover),
                    background: None,
                    facts: rsing_library::SongFacts {
                        key,
                        length_ms: 150_000.0 + (i * 17 % 160) as f64 * 1000.0,
                        marks: 1 + (i % 5) as u8,
                        changed: NOW - (i as i64 % 90) * DAY,
                        duet: false,
                    },
                }
            })
            .collect();
        Self {
            library,
            settings,
            history,
            covers,
        }
    }

    pub fn refresh(&self, state: &mut SongSelectState) {
        state.refresh(
            &self.library,
            &ListContext {
                favourites: &self.settings.favourites,
                history: Some(&self.history),
                level: 0,
                now: NOW,
            },
        );
    }

    pub fn view<'a>(
        &'a self,
        state: &'a SongSelectState,
        browsing: &'a Browsing,
    ) -> SongSelectView<'a> {
        SongSelectView {
            library: &self.library,
            state,
            settings: &self.settings,
            history: Some(&self.history),
            browsing,
            root: std::path::Path::new("/srv/karaoke/Songs"),
            reading: false,
            // The key that most players have, wherever the picture is made.
            edit_hint: Some(editor::song_list_hint(open_key())),
            leaders: &[],
            karaoke: false,
            eq_levels: &[0.3; 16],
            motion: None,
        }
    }
}

/// The key that opens a song in the editor, by its name in this language.
fn open_key() -> String {
    let keys = rsing_ui::editor::Keymap::default();
    let own = &keys.chords(rsing_ui::editor::Command::Open)[0];
    own.shown(|_| None, cfg!(target_os = "macos"))
}

fn past(i: usize) -> SongPast {
    let result = |name: &str, score| {
        Some(BestResult {
            name: name.into(),
            score,
            part: 0,
        })
    };
    let own = result("Alexandra", 4_120 + (i as i64 * 377) % 3_000);
    let solo = |levels| [levels, [None, None, None], [None, None, None]];
    SongPast {
        plays: 1 + (i * 7 % 23) as u32,
        best: solo(std::array::from_fn(|_| match i % 2 {
            0 => result("Kim", 8_450),
            _ => own.clone(),
        })),
        own: solo(std::array::from_fn(|_| own.clone())),
    }
}

/// The first song as a duet with records of its parts at all difficulties.
pub(super) fn make_duet(
    fixture: &mut Fixture,
    singers: [Option<&str>; 2],
    records: [Option<(&str, i64)>; 2],
) {
    let song = &mut fixture.library[0];
    song.facts.duet = true;
    [song.metadata.p1, song.metadata.p2] = singers.map(|name| name.map(String::from));
    let mut past = SongPast {
        plays: 7,
        ..Default::default()
    };
    for (part, record) in [1, 2].into_iter().zip(records) {
        let Some((name, score)) = record else {
            continue;
        };
        past.best[part] = std::array::from_fn(|_| {
            Some(BestResult {
                name: name.into(),
                score,
                part: part as u8,
            })
        });
    }
    fixture.history.insert(song.facts.key.clone(), past);
}

/// A bright disc on a dark ground, in two hues that differ from song to song.
fn picture(gpu: &Gpu, i: usize) -> rsing_render::ImageTexture {
    const SIDE: usize = 512;
    // Neighbors in the list lie far apart on the color wheel.
    let hue = i as f32 * 0.382;
    let color = |hue: f32, light: f32| {
        [0.0, 1.0 / 3.0, 2.0 / 3.0].map(|shift| {
            let wave = ((hue + shift) * std::f32::consts::TAU).cos();
            light * (0.6 + 0.4 * wave)
        })
    };
    let (ground, disc) = (color(hue, 0.35), color(hue + 0.42, 0.95));
    let rgba = (0..SIDE * SIDE)
        .flat_map(|pixel| {
            let [x, y] = [pixel % SIDE, pixel / SIDE].map(|v| (v as f32 + 0.5) / SIDE as f32);
            let edge = (x - 0.5).hypot(y - 0.5);
            // One pixel of the edge is mixed, so that it is smooth.
            let inside = ((0.36 - edge) * SIDE as f32 + 0.5).clamp(0.0, 1.0);
            let light = 0.8 + 0.4 * y;
            let [r, g, b] = std::array::from_fn(|c| {
                let mixed = ground[c] + (disc[c] - ground[c]) * inside;
                (mixed * light * 255.0).min(255.0) as u8
            });
            [r, g, b, 255]
        })
        .collect();
    let data = rsing_render::ImageData {
        width: SIDE as u32,
        height: SIDE as u32,
        rgba,
    };
    rsing_render::ImageTexture::from_rgba8(gpu, &data)
}

/// Draw one scene. The medley queue goes into its own list, above the cards.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw<'a>(
    scene: &str,
    fixture: &'a mut Fixture,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    overlay: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> Vec<SongSelectCardLayer<'a>> {
    let medley = scene.starts_with("songs-medley");
    if matches!(scene, "songs-empty" | "songs-scanning") {
        fixture.library.clear();
    }
    if scene == "songs-loading" {
        // The selected cover has just arrived, the others have not.
        fixture.covers = covers::Covers::new();
        let path = PathBuf::from("synthetic-cover-0.png");
        fixture.covers.set(path, picture(gpu, 0));
        fixture.covers.fade_in(0.5);
    }
    if scene == "songs-long-names" {
        let song = &mut fixture.library[0];
        song.title = "A remarkably long synthetic title that keeps going (Live)".into();
        song.artist = "The Extraordinarily Verbose Orchestra feat. Somebody Else".into();
        song.metadata.language = vec!["Portuguese".into(), "English".into()];
        song.metadata.genre = ["Progressive Symphonic Folk Metal", "Rock", "Musical"]
            .map(String::from)
            .into();
        let mut long = past(0);
        for (best, own) in long.best[0].iter_mut().zip(&mut long.own[0]) {
            best.as_mut().unwrap().name = "Maximiliane-Alexandra".into();
            best.as_mut().unwrap().score = 10_000;
            own.as_mut().unwrap().name = "Wolfgang Amadeus".into();
        }
        fixture.history.insert(song.facts.key.clone(), long);
    }
    if scene.contains("-facts") {
        let song = &mut fixture.library[0].metadata;
        song.year = Some(1984);
        song.language = vec!["German".into()];
        song.genre = ["Pop", "Rock", "Ballad"].map(String::from).into();
        song.edition = vec!["Invented Party Hits".into()];
        song.tags = vec!["Christmas".into(), "Slow".into()];
    }
    if scene == "songs-artists" {
        let names = ["Orbit", "Teapots", "Embers", "Lampposts", "Ferry"];
        for (i, song) in fixture.library.iter_mut().enumerate() {
            let letter = (b'A' + (i % 26) as u8) as char;
            song.artist = format!("{letter}{} {}", "lderney".repeat(i % 2), names[i % 5]);
        }
    }
    if scene.starts_with("songs-duet") {
        // Beside the selected song, too, but not everywhere.
        for song in fixture.library.iter_mut().step_by(3) {
            (song.facts.duet, song.medley) = (true, None);
        }
    }
    match scene {
        "songs-duet" => {
            let records = [Some(("Kim", 8_450)), Some(("Alexandra", 6_120))];
            make_duet(fixture, [None, None], records);
        }
        "songs-duet-one-record" => {
            make_duet(fixture, [None, None], [None, Some(("Robin", 7_310))]);
        }
        "songs-duet-long-names" => {
            let singers = ["Ember", "The Northern Lighthouse Choir"].map(Some);
            let records = [Some(("Maximiliane-Alexandra", 10_000)), Some(("", 3_480))];
            make_duet(fixture, singers, records);
            let song = &mut fixture.library[0].metadata;
            song.language = vec!["Portuguese (Brazil)".into(), "English".into()];
            song.genre = vec!["Progressive Symphonic Folk Metal Musical".into()];
        }
        _ => {}
    }
    let mut state = if medley {
        SongSelectState::for_medley(&fixture.library)
    } else {
        SongSelectState::new(&fixture.library)
    };
    if scene == "songs-fast-year" {
        state.sort = SongSort::Year;
    }
    if scene == "songs-artists" {
        state.group_by = rsing_library::GroupBy::Artist;
    }
    let lists = panels::tests::playlists();
    let songs = fixture.library.len();
    state.playlists = lists
        .iter()
        .map(|(name, places)| {
            (
                name.to_string(),
                places.clone().filter(|at| *at < songs).collect(),
            )
        })
        .collect();
    fixture.refresh(&mut state);
    let evening = Group::playlist(lists[1].0).code().to_string();
    let (group, song) = match scene {
        "songs-playlist-group" => (evening.as_str(), 21),
        "songs-favourite" => ("/favourites", 0),
        "songs-first-time" => ("/never-sung", 2),
        "songs-most-sung" => ("/most-sung", 13),
        "songs-folder-first" => ("70s", 0),
        "songs-folder-middle" => ("Film Music", 4),
        "songs-folder-last" => ("Rock", 8),
        "songs-duet-group" => ("/duets", 12),
        _ => ("/all", 0),
    };
    if !medley && !fixture.library.is_empty() {
        let key = fixture.library[song].facts.key.clone();
        state.restore(&fixture.library, group, &key);
    }
    let search = match scene {
        "songs-lyrics" => "MIDnight",
        "songs-letters" => "Dragon",
        "songs-title" => "lantern",
        "songs-artist" => "teapots",
        "songs-facts" => "deutsch 80er rock",
        "songs-facts-tags" => "party christmas dragon",
        "songs-facts-words" => "sky 1984",
        "songs-medley-facts" => "german rock 1984",
        "songs-letter" => "i",
        "songs-no-match" => "absent",
        "songs-long-search" => "a search text that is much longer than the field it is typed into",
        _ => "",
    };
    state.set_filter(search.into(), &fixture.library);
    let mut browsing = Browsing::default();
    if scene.starts_with("songs-fast") {
        // The arrow key is held for three seconds.
        browsing.held.press(1, false);
        for _ in 0..180 {
            state.browse(browsing.held.advance(1000.0 / 60.0));
        }
    } else {
        browsing.rested_ms = 10_000.0;
    }
    if scene == "songs-artists" {
        for _ in 0..4 {
            state.jump_category(1, &fixture.library);
        }
        browsing.held.show_heading(true);
    }
    state.carousel.scroll = state.cursor as f64;

    let mut mode = medley::MedleyMode::new();
    mode.enabled = true;
    if medley {
        let queued = match scene {
            "songs-medley-empty" => 0,
            "songs-medley-full" => 10,
            _ => 3,
        };
        // The song that is found must not wait there already.
        let first = usize::from(scene == "songs-medley-facts");
        mode.queue = (first..first + queued).collect();
        mode.browser_focus = (scene == "songs-medley-full").then_some(0);
        state.set_queued_songs(&fixture.library, &mode.queue);
    }
    let browser_w = if medley {
        w * medley::BROWSER_FRACTION
    } else {
        w
    };
    // The song is in the playlist at hand.
    // The playlist on the screen, otherwise the one that was used last.
    let shown = usize::from(scene == "songs-playlist-group");
    let (name, songs) = &lists[shown];
    let selected = state.selected(&fixture.library);
    browsing.listed.name = match scene {
        "songs-playlist-long-name" => Some("Songs for the long way home in winter".into()),
        // None was used yet.
        "songs-first-time" => None,
        _ => Some(name.to_string()),
    };
    browsing.listed.there =
        browsing.listed.name.is_some() && selected.is_some_and(|song| songs.contains(&song));
    browsing.listed.all = match scene {
        "songs-playlist-long-name" => browsing.listed.name.iter().cloned().collect(),
        "songs-playlists-many" => (1..=12).map(|i| format!("Evening {i}")).collect(),
        _ => lists
            .iter()
            .filter(|(_, songs)| selected.is_some_and(|song| songs.contains(&song)))
            .map(|(name, _)| name.to_string())
            .collect(),
    };
    if scene.starts_with("songs-leaders") {
        use rsing_library::BestList::{Top3, Top5};
        let five = scene == "songs-leaders-five";
        fixture.settings.best_list = if five { Top5 } else { Top3 };
        fixture.settings.song_counter = true;
    }
    fixture.settings.song_difficulty = scene != "songs-no-difficulty";
    let leaders = [
        ("Kim", 8_450),
        ("Alexandra", 7_310),
        ("Robin", 6_120),
        ("Charlotte", 5_480),
        ("Sam", 990),
    ];
    let leaders = leaders.map(|(name, score)| {
        let (name, part) = (name.into(), 0);
        BestResult { name, score, part }
    });
    let mut view = fixture.view(&state, &browsing);
    view.reading = scene == "songs-scanning";
    view.leaders = &leaders;
    if scene.starts_with("songs-playback") {
        // Over a video the name and the keys are there for some seconds.
        let video = f32::from(scene == "songs-playback-video");
        let song = &fixture.library[song];
        let (jukebox, covers) = (jukebox::playing(true), &fixture.covers);
        return jukebox::draw(&jukebox, song, video, covers, gpu, text, list, w, h, hits);
    }
    let layers = draw_song_select(&view, &fixture.covers, gpu, text, list, browser_w, h, hits);
    if medley {
        medley::draw_queue(&mode, &fixture.library, gpu, text, overlay, w, h, hits);
    }
    if let Some(panel) = scene.strip_prefix("songs-panel-") {
        let view = panels::tests::scene(panel, &fixture.library);
        rsing_ui::list_panel::draw(&view, gpu, text, list, w, h, hits);
    }
    layers
}
