use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use rsing_render::{FontSpec, TextRenderer};

use super::layout::{lay, Basis, Kind};
use super::markdown::{Span, Style};
use super::pages::WRITTEN;
use super::*;

fn folder(language: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/help")
        .join(language)
}

fn names(folder: &Path, ending: &str) -> BTreeSet<String> {
    let files = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path());
    let wanted = files.filter(|path| path.extension().is_some_and(|e| e == ending));
    let stems = wanted.map(|path| path.file_stem().unwrap().to_str().unwrap().to_string());
    stems.collect()
}

fn texts_of(block: &Block) -> Vec<&Vec<Span>> {
    match block {
        Block::Heading { text, .. } | Block::Paragraph(text) | Block::Small(text) => vec![text],
        Block::List(items) => items.iter().map(|item| &item.text).collect(),
        Block::Table { head, rows } => head.iter().chain(rows.iter().flatten()).collect(),
        Block::Note(texts) => texts.iter().collect(),
        Block::Code(_) | Block::Picture { .. } => Vec::new(),
    }
}

/// All links of a page.
fn links(blocks: &[Block]) -> BTreeSet<String> {
    let spans = blocks.iter().flat_map(texts_of).flatten();
    spans.filter_map(|span| span.link.clone()).collect()
}

fn headings(blocks: &[Block]) -> Vec<Vec<String>> {
    let names = blocks.iter().filter_map(|block| match block {
        Block::Heading { names, .. } => Some(names.clone()),
        _ => None,
    });
    names.collect()
}

fn file_blocks(page: &pages::Page, language: Language) -> Vec<Block> {
    markdown::parse(page.file(language))
}

#[test]
fn the_screen_controls_follow_the_target_heading_before_the_description() {
    for language in WRITTEN {
        for section in [None, Some("People"), Some("PhoneInvite")] {
            let help = Help::new("party", section).with_controls(
                vec![Control {
                    keys: vec!["Ctrl+|_*".into()],
                    buttons: "Y".into(),
                    effect: "Test".into(),
                }],
                "Gamepad".into(),
            );
            let i = pages::index_of("party").unwrap();
            let blocks = help.blocks(i, language);
            let target = blocks
                .iter()
                .position(|block| {
                    matches!(block, Block::Heading {names, ..}
                if section.is_none_or(|id| names.iter().any(|s| s == id)))
                })
                .unwrap();
            let Block::Table { head, rows } = &blocks[target + 1] else {
                panic!("table before prose")
            };
            assert_eq!(head[2][0].text, "Gamepad");
            assert_eq!(rows[0][1][0].text, "Ctrl+|_*");
            assert_eq!(rows[0][1][0].style, Style::Code);
            assert_eq!(rows[0][2][0].text, "Y");
            assert_eq!(blocks.len(), pages::at(i).blocks(language).len() + 1);
            let other = pages::index_of("players").unwrap();
            assert_eq!(
                help.blocks(other, language).len(),
                pages::at(other).blocks(language).len()
            );
        }
    }
}

#[test]
fn the_selected_language_controls_the_article_and_its_pictures() {
    for language in Language::ALL {
        let expected = if WRITTEN.contains(&language) {
            language
        } else {
            Language::English
        };
        assert_eq!(pages::written(language), expected);
        if language != expected {
            assert_eq!(pages::at(0).file(language), pages::at(0).file(expected));
            assert!(pages::picture("results", language) == pages::picture("results", expected));
            continue;
        }
        let path = folder(language.code());
        for page in pages::all() {
            let file = std::fs::read_to_string(path.join(format!("{}.md", page.id))).unwrap();
            assert!(page.file(language) == file, "{language:?}/{}", page.id);
        }
        // The picture exporter bootstraps missing assets with a copy of one
        // screenshot. Catch an unfinished export even if all sizes match.
        let mut images = HashSet::new();
        for name in pages::picture_names() {
            let file = std::fs::read(path.join("pictures").join(format!("{name}.jpg"))).unwrap();
            let picture = pages::picture(name, language).unwrap();
            assert!(picture == file, "{language:?}/{name}");
            assert!(
                images.insert(picture),
                "duplicate picture {language:?}/{name}"
            );
        }
    }
}

#[test]
fn each_help_picture_has_one_export_recipe() {
    let table = std::fs::read(folder("").join("pictures.json")).unwrap();
    let table: serde_json::Value = serde_json::from_slice(&table).unwrap();
    let mut exported = BTreeSet::new();
    for recipe in table["pictures"].as_array().unwrap() {
        let name = recipe["name"].as_str().unwrap();
        assert!(exported.insert(name), "duplicate recipe for {name}");
        let scene = recipe["scene"].as_str().unwrap();
        let file = recipe["file"].as_str().unwrap();
        if recipe["exporter"] == "export_karaoke_scenes" {
            // The exporter adds the prefix after it filters the scenes.
            assert_eq!(file, format!("karaoke-{scene}-{{language}}-1920x1080.png"));
        }
    }
    assert_eq!(exported, pages::picture_names().collect());
}

#[test]
fn the_folders_hold_exactly_the_pages_and_pictures_of_the_help() {
    let pages: BTreeSet<String> = pages::all().map(|page| page.id.to_string()).collect();
    assert_eq!(pages.len(), pages::count(), "no page twice");
    let pictures: BTreeSet<String> = pages::picture_names().map(String::from).collect();
    for language in WRITTEN {
        let code = language.code();
        assert_eq!(names(&folder(code), "md"), pages, "{code}");
        assert_eq!(
            names(&folder(code).join("pictures"), "jpg"),
            pictures,
            "{code}"
        );
        // Every picture is used, and every used one is there.
        let used: BTreeSet<String> = pages::all()
            .flat_map(|page| file_blocks(page, language))
            .filter_map(|block| match block {
                Block::Picture { name, alt } => {
                    assert!(!alt.is_empty(), "{name} needs a description");
                    Some(name)
                }
                _ => None,
            })
            .collect();
        assert_eq!(used, pictures, "{code}");
    }
}

#[test]
fn pictures_are_wide_enough_and_the_same_size_in_every_language() {
    for name in pages::picture_names() {
        let sizes = WRITTEN.map(|language| pages::picture_size(name, language).unwrap());
        assert!(
            sizes.iter().all(|&size| size == sizes[0]),
            "{name}: {sizes:?}"
        );
        assert!(sizes[0].0 >= 1000.0, "{name}: {sizes:?}");
        let data = pages::picture(name, Language::Hindi).unwrap();
        let picture = rsing_render::decode_image_rgba8(data).unwrap();
        assert_eq!((picture.width as f32, picture.height as f32), sizes[0]);
    }
}

#[test]
fn all_translations_have_the_same_structure_and_links() {
    for page in pages::all() {
        let en = file_blocks(page, Language::English);
        // The same blocks in the same order, with as many items, rows and links.
        let shape = |blocks: &[Block]| -> Vec<String> {
            let shape = |block: &Block| match block {
                Block::Heading { level, names, .. } => {
                    let id = names.get(1).cloned().unwrap_or_default();
                    format!("heading {level} {id}")
                }
                Block::Paragraph(_) => "paragraph".into(),
                Block::Small(_) => "small".into(),
                Block::List(items) => format!("list {}", items.len()),
                Block::Table { head, rows } => format!("table {}x{}", head.len(), rows.len()),
                Block::Note(_) => "note".into(),
                Block::Code(_) => "code".into(),
                Block::Picture { name, .. } => format!("picture {name}"),
            };
            blocks.iter().map(shape).collect()
        };
        let goals = |blocks: &[Block]| -> Vec<String> {
            let all = links(blocks).into_iter();
            let mut goals: Vec<String> = all
                .map(|l| l.split('#').next().unwrap().to_string())
                .collect();
            goals.sort();
            goals
        };
        for language in WRITTEN.into_iter().skip(1) {
            let other = file_blocks(page, language);
            assert_eq!(shape(&en), shape(&other), "{language:?}/{}", page.id);
            assert_eq!(
                goals(&en),
                goals(&other),
                "links of {language:?}/{}",
                page.id
            );
        }
    }
}

#[test]
fn the_song_records_list_matches_the_eligible_modes_in_each_language() {
    use crate::{i18n::translate, rules::Mode};

    let page = pages::at(pages::index_of("modes").unwrap());
    for language in WRITTEN {
        let blocks = page.blocks(language);
        let heading = blocks.iter().position(|b| {
            matches!(b, Block::Heading { names, .. } if names.iter().any(|id| id == "SongRecords"))
        }).expect("song records section");
        let listed: BTreeSet<_> = blocks[heading + 1..]
            .iter()
            .take_while(|block| !matches!(block, Block::Heading { .. }))
            .filter(|block| matches!(block, Block::List(_)))
            .flat_map(texts_of)
            .flatten()
            .filter(|span| span.style == Style::Bold)
            .map(|span| span.text.as_str())
            .collect();
        let eligible: BTreeSet<_> = Mode::ALL
            .into_iter()
            .filter(|mode| mode.promises_records())
            .map(|mode| translate(language, mode.name()))
            .collect();
        assert_eq!(listed, eligible, "{language:?}");
    }
}

#[test]
fn every_link_leads_somewhere() {
    for language in WRITTEN {
        let code = language.code();
        for (index, page) in pages::all().enumerate() {
            for link in links(&file_blocks(page, language)) {
                let goal = pages::goal(index, &link);
                let (goal, heading) = goal.unwrap_or_else(|| panic!("{code}/{}: {link}", page.id));
                if let Some(heading) = heading {
                    let there = headings(&file_blocks(pages::at(goal), language));
                    let found = there.iter().any(|names| names[0] == heading);
                    assert!(found, "{code}/{}: {link}", page.id);
                }
            }
        }
    }
    assert_eq!(pages::goal(0, "https://example.org"), None);
    assert_eq!(pages::goal(0, "nowhere.md"), None);
    assert_eq!(pages::goal(3, "#here"), Some((3, Some("here"))));
}

#[test]
fn pages_begin_with_their_title_and_end_with_the_notice() {
    for language in WRITTEN {
        let code = language.code();
        let mut titles = HashSet::new();
        for page in pages::all() {
            let source = page.file(language);
            assert!(source.starts_with("# "), "{code}/{}", page.id);
            let blocks = file_blocks(page, language);
            let tops = blocks
                .iter()
                .filter(|b| matches!(b, Block::Heading { level: 1, .. }));
            assert_eq!(tops.count(), 1, "{code}/{}", page.id);
            let Some(Block::Small(last)) = blocks.last() else {
                panic!("{code}/{}: no notice", page.id);
            };
            let ai = pages::localized(language, ["with AI", "mit KI", "con IA", "l’IA"]);
            assert!(plain(last).contains(ai), "{code}/{}", page.id);
            assert!(titles.insert(page.title(language)), "{code}/{}", page.id);
            // Two headings with one name could not be told apart.
            let names: Vec<String> = headings(&blocks).into_iter().flatten().collect();
            let unique: HashSet<&String> = names.iter().collect();
            assert_eq!(unique.len(), names.len(), "{code}/{}: {names:?}", page.id);
        }
    }
}

#[test]
fn every_setting_and_every_screen_has_a_page() {
    use crate::settings_page::Category;
    let settings = pages::at(pages::index_of("settings").unwrap());
    let has = |page: &pages::Page, language, name: &str| {
        let headings = headings(&file_blocks(page, language));
        headings.iter().any(|names| names.iter().any(|n| n == name))
    };
    for language in WRITTEN {
        let code = language.code();
        for row in Row::ALL {
            let name = heading_of(row);
            assert!(
                has(settings, language, &name),
                "{code}: {name} in settings.md"
            );
        }
        for category in Category::ALL {
            let name = heading_of_category(category);
            assert!(
                has(settings, language, &name),
                "{code}: {name} in settings.md"
            );
        }
        use AppState::*;
        for state in [
            Splash,
            MainMenu,
            SingMenu,
            PartyMenu,
            SavedGame,
            OpenMic,
            Medley,
            Stats,
            Profiles,
            ChallengeSetup,
            ChallengeRound,
            ChallengeTable,
            ConfirmChallengeExit,
            Settings,
            PitchTest,
            ModelTest,
            PlayerSelect,
            SongSelect,
            Countdown,
            Gameplay,
            ConfirmExit,
            ConfirmQuit,
            ConfirmCopy,
            ConfirmCanti,
            ConfirmReset,
            Results,
            Editor,
            ConfirmEditor,
            Converter,
            ChartCheck,
            Party,
            ConfirmPartyExit,
        ] {
            let (page, heading) = page_for(state);
            let page = pages::at(pages::index_of(page).expect("a page"));
            if let Some(heading) = heading {
                assert!(
                    has(page, language, heading),
                    "{code}: {heading} for {state:?}"
                );
            }
        }
    }
}

/// Rows of a table with keys, as text.
fn key_rows(blocks: &[Block]) -> Vec<(String, usize)> {
    let mut title = String::new();
    let mut rows = Vec::new();
    for block in blocks {
        match block {
            Block::Heading { text, .. } => title = plain(text),
            Block::Table { rows: table, .. } => rows.extend(table.iter().map(|row| {
                let keys = row[0].iter().filter(|span| span.style == Style::Code);
                (title.clone(), keys.count())
            })),
            _ => {}
        }
    }
    rows
}

#[test]
fn the_page_of_the_keys_is_the_table_of_the_game() {
    let page = pages::at(pages::index_of("keys").unwrap());
    let file = page.file(Language::English);
    let table = keys::table(Language::English, None);
    assert!(file.starts_with(&table), "docs/help/en/keys.md:\n{table}");
    // The files for the wiki show shortcuts for both platforms.
    let counts = |blocks: &[Block]| -> Vec<usize> {
        key_rows(blocks).into_iter().map(|(_, keys)| keys).collect()
    };
    let en = counts(&markdown::parse(&table));
    for language in WRITTEN {
        assert_eq!(counts(&file_blocks(page, language)), en, "{language:?}");
    }
    for language in [Language::Spanish, Language::French] {
        assert!(
            page.file(language)
                .starts_with(&keys::table(language, None)),
            "{language:?} key table"
        );
    }
    let en = counts(&page.blocks(Language::English));
    for language in Language::ALL {
        let blocks = page.blocks(language);
        assert_eq!(counts(&blocks), en, "{language:?}");
        for block in &blocks {
            let Block::Table { rows, .. } = block else {
                continue;
            };
            for span in rows.iter().flat_map(|row| &row[0]) {
                let key = span.style != Style::Code || keys::is_key(&span.text);
                assert!(key, "{language:?}: {}", span.text);
            }
        }
    }
}

#[test]
fn keyboard_help_names_only_the_shortcuts_of_the_platform() {
    let mac = keys::table(Language::German, Some(true));
    let other = keys::table(Language::German, Some(false));
    for (command, control) in [
        ("Cmd+E", "Strg+E"),
        ("Cmd+R", "Strg+R"),
        ("Ctrl+M", "Strg+M"),
        ("Cmd+F", "F11"),
    ] {
        assert!(mac.contains(command) && !mac.contains(control), "{command}");
        assert!(
            other.contains(control) && !other.contains(command),
            "{control}"
        );
    }
    assert!(!mac.contains("Cmd+M"));
}

#[test]
fn the_keys_page_shows_the_players_shortcut_for_the_editor() {
    let help = Help::new("keys", None).with_editor_key(Some("Ctrl+G".into()));
    let blocks = help.blocks(help.shown().page, Language::English);
    let words = blocks.iter().flat_map(words_of).collect::<Vec<_>>();
    assert!(words.iter().any(|text| text.contains("Ctrl+G")));
    assert!(!words
        .iter()
        .any(|text| text.contains("Ctrl+E") || text.contains("Cmd+E")));
}

#[test]
fn keys_are_told_from_files() {
    for key in [
        "F1",
        "Ctrl+E",
        "Page Up",
        "Strg+Umschalt+Bild ↑",
        "A–Z",
        "1–4",
        "+",
        "Ctrl++",
        "←",
        "Leertaste",
        "/",
        "Alt+P",
    ] {
        assert!(keys::is_key(key), "{key}");
    }
    for other in [
        "song.txt",
        "#MP3",
        "RSING_SONGS",
        "F99",
        "macos-arm64",
        "",
        "a+b c",
    ] {
        assert!(!keys::is_key(other), "{other}");
    }
}

#[test]
fn every_sign_is_in_the_fonts_and_every_text_has_room() {
    let mut text = TextRenderer::embedded_only();
    for language in Language::ALL {
        for (index, page) in pages::all().enumerate() {
            // Other languages differ only in the page of the keys.
            if pages::written(language) != language && page.id != "keys" {
                continue;
            }
            let source: String = page.source(language).split_whitespace().collect();
            let mut signs: Vec<char> = source.chars().collect();
            signs.sort();
            signs.dedup();
            // Signs of some scripts are drawn only together with others.
            if pages::written(language) == language {
                for sign in signs {
                    let font = FontSpec::body(18.0);
                    assert!(text.embeds(&sign.to_string(), font), "{}: {sign}", page.id);
                }
            }
            // The narrowest page: a window of 4:3.
            for width in [572.0, 860.0] {
                let basis = Basis {
                    page: index,
                    language,
                    width,
                    scale: 1.0,
                };
                let laid = lay(&page.blocks(language), basis, &mut text);
                for piece in &laid.pieces {
                    let inside = piece.rect.x >= 0.0 && piece.rect.right() <= width + 1.0;
                    assert!(inside, "{language:?} {}: {piece:?}", page.id);
                    assert!(piece.rect.bottom() <= laid.height + 0.5);
                }
                // A long line of code is not wrapped.
                for piece in &laid.pieces {
                    let Kind::Text {
                        text: line, font, ..
                    } = &piece.kind
                    else {
                        continue;
                    };
                    let needed = text.measure(line, *font, None).0;
                    let right = piece.rect.x + needed;
                    assert!(right <= width + 6.0, "{language:?} {}: {line}", page.id);
                }
            }
        }
    }
}

/// A help that was drawn once, without a window.
fn drawn(help: &mut Help, language: Language) {
    let basis = Basis {
        page: help.shown().page,
        language,
        width: 800.0,
        scale: 1.0,
    };
    let blocks = pages::at(basis.page).blocks(language);
    help.laid = lay(&blocks, basis, &mut TextRenderer::embedded_only());
    help.view = 600.0;
    help.limit = (help.laid.height + 72.0 - help.view).max(0.0);
}

const EN: Language = Language::English;

#[test]
fn back_leads_to_where_one_came_from() {
    let mut help = Help::new("songs", None);
    drawn(&mut help, EN);
    help.key(Key::Left, EN);
    help.key(Key::Right, EN);
    help.key(Key::Down, EN);
    let place = help.place;
    assert!(place.scroll > 0.0 && place.inside);
    // A link leads into the text of another page.
    let mut items = help.laid.items.iter();
    let link = items
        .position(|item| matches!(item.goal, Goal::Link(_)))
        .unwrap();
    help.click(Target::Item(link));
    assert_ne!(help.page(), "songs");
    assert_eq!((help.place.scroll, help.place.inside), (0.0, true));
    help.click(Target::Page(pages::index_of("editor").unwrap()));
    assert_eq!((help.page(), help.place.scroll), ("editor", 0.0));
    help.key(Key::Esc, EN);
    help.key(Key::Backspace, EN);
    assert_eq!((help.page(), help.place), ("songs", place));
    // From the text to the list, and only then out of the help.
    assert_eq!(help.key(Key::Esc, EN), Outcome::Stays);
    assert_eq!(
        (help.place.inside, help.place.scroll),
        (false, place.scroll)
    );
    // Backspace never closes, Esc does.
    assert_eq!(help.key(Key::Backspace, EN), Outcome::Stays);
    assert_eq!(help.key(Key::Esc, EN), Outcome::Closed);
    assert_eq!(help.click(Target::Back), Outcome::Closed);
    assert_eq!(help.key(Key::Help, EN), Outcome::Closed);
}

#[test]
fn opening_help_scrolls_the_requested_page_without_moving_the_contents() {
    for (page, heading) in [("editor", None), ("party", Some("Tournament"))] {
        let mut help = Help::new(page, heading);
        drawn(&mut help, EN);
        assert!(help.place.inside);
        let before = help.place.scroll;
        help.key(Key::Down, EN);
        assert_eq!(help.page(), page);
        assert!(help.place.scroll > before);
        help.key(Key::Up, EN);
        assert_eq!(help.page(), page);
        assert_eq!(help.key(Key::Esc, EN), Outcome::Closed);
    }
}

#[test]
fn the_arrows_choose_a_page_and_then_move_in_it() {
    let mut help = Help::new("getting-started", None);
    help.key(Key::Left, EN);
    // The first and the last page are neighbors.
    help.key(Key::Up, EN);
    assert_eq!(help.page(), "about");
    help.key(Key::Down, EN);
    assert_eq!(help.page(), "getting-started");
    help.key(Key::End, EN);
    assert_eq!(help.page(), "about");
    help.key(Key::Home, EN);
    help.key(Key::Left, EN);
    help.key(Key::Down, EN);
    assert_eq!(help.page(), "songs");
    for enter in [Key::Right, Key::Enter, Key::Tab { back: false }] {
        drawn(&mut help, EN);
        help.key(enter, EN);
        assert!(help.place.inside, "{enter:?}");
        help.key(Key::Down, EN);
        help.key(Key::Right, EN);
        assert_eq!(help.page(), "songs");
        assert!(help.place.scroll > 0.0);
        help.key(Key::Left, EN);
        assert!(!help.place.inside && help.item.is_none());
    }
    // Pages that were only passed are no steps back.
    help.key(Key::Down, EN);
    assert_eq!((help.place.scroll, help.before.len()), (0.0, 0));
    assert_eq!(help.key(Key::Esc, EN), Outcome::Closed);
    for _ in 0..200 {
        help.click(Target::Page(3));
    }
    assert_eq!(help.before.len(), HISTORY);
    assert_eq!(Help::new("nothing", None).page(), "getting-started");
}

#[test]
fn scrolling_ends_at_both_ends() {
    let mut help = Help::new("editor", None);
    drawn(&mut help, EN);
    assert!(help.limit > 1000.0);
    help.key(Key::Left, EN);
    // The list may keep the focus while one reads.
    help.key(Key::PageDown, EN);
    assert_eq!((help.place.scroll, help.place.inside), (510.0, false));
    help.key(Key::PageUp, EN);
    help.key(Key::Enter, EN);
    help.key(Key::Up, EN);
    assert_eq!(help.place.scroll, 0.0);
    for key in [Key::PageDown, Key::Typed(' ')] {
        let before = help.place.scroll;
        help.key(key, EN);
        assert_eq!(help.place.scroll, before + 510.0);
    }
    assert!(!help.searching(), "a space alone searches nothing");
    help.key(Key::End, EN);
    help.wheel(3, false);
    assert_eq!(help.place.scroll, help.limit);
    help.key(Key::Home, EN);
    help.wheel(3, true);
    assert_eq!(help.place.scroll, 0.0, "the wheel over the contents");
}

#[test]
fn the_bar_beside_a_page_can_be_dragged() {
    let mut help = Help::new("editor", None);
    assert!(help.grab(Rect::new(0.0, 0.0, 8.0, 500.0), 10.0).is_none());
    drawn(&mut help, EN);
    let track = Rect::new(1000.0, 100.0, 8.0, 500.0);
    let grab = help.grab(track, 105.0).unwrap();
    assert_eq!(help.place.scroll, 0.0, "it does not jump");
    help.drag(grab, 9_000.0);
    assert_eq!(help.place.scroll, help.limit);
    help.drag(grab, -9_000.0);
    assert_eq!(help.place.scroll, 0.0);
    // A click beside the thumb brings it there.
    help.grab(track, 350.0).unwrap();
    assert!((help.place.scroll - help.limit / 2.0).abs() < 1.0);
    assert_eq!(help.click(Target::Bar), Outcome::Stays);
}

#[test]
fn the_search_ranks_headings_first_and_ignores_accents() {
    let mut help = Help::new("getting-started", None);
    for c in "JOKER".chars() {
        help.key(Key::Typed(c), EN);
    }
    assert_eq!(help.page(), "challenge");
    help.key(Key::Enter, EN);
    assert!(!help.searching());
    assert_eq!(help.place.page, pages::index_of("challenge").unwrap());
    help.key(Key::Esc, EN);
    assert_eq!(help.page(), "getting-started");

    let mut help = Help::new("songs", None);
    for c in "Mic Delay".chars() {
        help.key(Key::Typed(c), EN);
    }
    let first = help.section(0).unwrap();
    assert_eq!(first.heading, "Mic delay");
    let count = help.found.len();
    assert!(count > 1);
    help.key(Key::Up, EN);
    assert_eq!(help.chosen, count - 1);
    help.key(Key::Down, EN);
    assert_eq!(help.chosen, 0);
    // Every word has to be there.
    for c in " xyzzy".chars() {
        help.key(Key::Typed(c), EN);
    }
    assert!(help.found.is_empty());
    assert_eq!(help.page(), "songs", "the page before stays");
    help.key(Key::Enter, EN);
    assert_eq!(help.key(Key::Esc, EN), Outcome::Stays);
    assert!(!help.searching());

    let mut help = Help::new("songs", None);
    for c in "MIKROFONVERZOGERUNG".chars() {
        help.key(Key::Typed(c), Language::German);
    }
    assert!(!help.found.is_empty());
    help.key(Key::Backspace, Language::German);
    assert_eq!(help.query.chars().count(), 18);
}

#[test]
fn search_finds_translated_headings_without_accents() {
    for (language, query, heading) in [
        (
            Language::Spanish,
            "reproduccion aleatoria",
            "Reproducción aleatoria",
        ),
        (
            Language::French,
            "demarrer en plein ecran",
            "Démarrer en plein écran",
        ),
    ] {
        let mut help = Help::new("getting-started", None);
        for c in query.chars() {
            help.key(Key::Typed(c), language);
        }
        assert_eq!(help.page(), "settings");
        assert_eq!(help.section(0).unwrap().heading, heading);
    }
}

#[test]
fn enter_opens_links_and_pictures() {
    let mut help = Help::new("song-selection", None);
    drawn(&mut help, EN);
    let goals: Vec<Goal> = help
        .laid
        .items
        .iter()
        .map(|item| item.goal.clone())
        .collect();
    let picture = goals
        .iter()
        .position(|g| matches!(g, Goal::Picture(_)))
        .unwrap();
    for i in 0..goals.len() {
        help.key(Key::Tab { back: false }, EN);
        assert_eq!(help.item, Some(i));
        let top = help.place.scroll;
        let item = &help.laid.items[i];
        assert!(
            item.top() >= top && item.top() < top + help.view,
            "{i} is seen"
        );
        if i == picture {
            help.key(Key::Enter, EN);
            assert!(help.picture.is_some());
            // Nothing below it moves.
            help.key(Key::Down, EN);
            help.key(Key::Typed('x'), EN);
            assert_eq!((help.place.scroll, help.searching()), (top, false));
            assert_eq!(help.key(Key::Esc, EN), Outcome::Stays);
            assert!(help.picture.is_none());
        }
    }
    let link = goals
        .iter()
        .position(|g| matches!(g, Goal::Link(_)))
        .unwrap();
    let page = help.page();
    help.click(Target::Item(link));
    assert_eq!(help.before.len(), 1);
    help.click(Target::Back);
    assert_eq!(help.page(), page);
    help.click(Target::Item(999));
    assert_eq!(help.page(), page);
}
