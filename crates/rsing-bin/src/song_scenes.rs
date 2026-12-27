//! Synthetic songs, history and covers for pictures of the song selection.

use super::song_select::{draw_song_select, Browsing, SongSelectCardLayer, SongSelectView};
use super::*;
use rsing_library::stats::{BestResult, SongHistory, SongPast};
use rsing_library::{Settings, SongIndexEntry, SongSort};
use rsing_ui::{ListContext, SongSelectState};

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
    "songs-long-search",
    "songs-no-match",
    "songs-favourite",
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
    "songs-panel-menu",
    "songs-panel-playlists",
    "songs-panel-playlist",
    "songs-panel-name",
    "songs-panel-folders",
    "songs-panel-skipped",
    "songs-panel-files",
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
            edit_hint: Some(editor::song_list_hint("Ctrl+E".into())),
            leaders: &[],
            eq_levels: &[0.3; 16],
            motion: None,
        }
    }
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

/// Two colors that differ from song to song.
fn picture(gpu: &Gpu, i: usize) -> rsing_render::ImageTexture {
    let shade = |k: usize| (40 + (i * 67 + k * 83) % 170) as u8;
    let rgba = (0..64 * 64)
        .flat_map(|pixel: usize| {
            let (x, y) = (pixel % 64, pixel / 64);
            let ring = (x as i32 - 32).pow(2) + (y as i32 - 32).pow(2) < 24 * 24;
            let k = usize::from(ring) * 2;
            let light = (y / 2) as u8;
            [shade(k) + light, shade(k + 1) + light, shade(k + 2), 255]
        })
        .collect();
    let data = rsing_render::ImageData {
        width: 64,
        height: 64,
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
        song.metadata.genre = vec!["Progressive Symphonic Folk Metal".into()];
        let mut long = past(0);
        for (best, own) in long.best[0].iter_mut().zip(&mut long.own[0]) {
            best.as_mut().unwrap().name = "Maximiliane-Alexandra".into();
            best.as_mut().unwrap().score = 10_000;
            own.as_mut().unwrap().name = "Wolfgang Amadeus".into();
        }
        fixture.history.insert(song.facts.key.clone(), long);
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
    fixture.refresh(&mut state);
    let (group, song) = match scene {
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
        "songs-title" => "tide",
        "songs-artist" => "fields",
        "songs-letter" => "i",
        "songs-no-match" => "absent",
        "songs-long-search" => "a search text that is much longer than the field it is typed into",
        _ => "",
    };
    state.set_filter(search.into(), &fixture.library);
    let mut browsing = Browsing::default();
    if scene.starts_with("songs-fast") {
        // The arrow key is held for three seconds.
        browsing.held.press(1);
        for _ in 0..180 {
            state.browse(browsing.held.advance(1000.0 / 60.0));
        }
    } else {
        browsing.rested_ms = 10_000.0;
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
        mode.queue = (0..queued).collect();
        mode.browser_focus = (scene == "songs-medley-full").then_some(0);
        state.set_queued_songs(&fixture.library, &mode.queue);
    }
    let browser_w = if medley {
        w * medley::BROWSER_FRACTION
    } else {
        w
    };
    if scene == "songs-leaders" {
        fixture.settings.best_list = rsing_library::BestList::PerPlayer;
        fixture.settings.song_counter = true;
    }
    let leaders = [("Kim", 8_450), ("Alexandra", 7_310), ("Robin", 6_120)].map(|(name, score)| {
        let (name, part) = (name.into(), 0);
        BestResult { name, score, part }
    });
    let mut view = fixture.view(&state, &browsing);
    view.reading = scene == "songs-scanning";
    view.leaders = &leaders;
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
