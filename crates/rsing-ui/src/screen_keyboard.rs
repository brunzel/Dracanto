//! Letters to write with a game controller: names of players and the search.
//!
//! The keyboard has pages, one or two for every alphabet of the languages of the
//! game. It has no text of its own. [`ScreenKeyboard::press`] tells what a key
//! writes, and the field that is open takes it like a letter from the real
//! keyboard. Marks that belong to a letter are written behind it, and those that
//! change it, like Vietnamese tones and Japanese voicing, replace it.
//!
//! Chinese characters and kanji cannot be written here: they need a dictionary.

use rsing_library::Language;
use rsing_render::{
    DrawList, FontSpec, Gpu, PadSign, Rect, TextRenderer, ACCENT, ACCENT_HOT, PANEL_BORDER, SCRIM,
    SURFACE, SURFACE_SOFT, TEXT, TEXT_DIM,
};

use crate::i18n::tr;
use crate::pad;
use crate::starlight::{fit, label};
use crate::viewport_scale;

/// One alphabet. Keys of a row stand behind each other; each is one character.
struct Page {
    /// How the page is called in its own letters.
    name: &'static str,
    rows: &'static [&'static str],
    /// The languages that begin with it.
    languages: &'static [Language],
}

const LATIN: Page = Page {
    name: "ABC",
    rows: &["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm-.&"],
    languages: &[],
};

const NUMBERS: Page = Page {
    name: "BPM",
    rows: &["123456", "7890.,"],
    languages: &[],
};

const PAGES: [Page; 17] = [
    LATIN,
    Page {
        name: "ÄÉÑ",
        rows: &["äöüßàáâãåæ", "çèéêëìíîïñ", "òóôõøœùúûÿ", "ğıİşɓɗƙƴ¿¡"],
        languages: &[],
    },
    Page {
        name: "ĂÂĐ",
        rows: &[
            "aăâbcdđeêg",
            "hiklmnoôơp",
            "qrstuưvxy",
            "\u{300}\u{301}\u{309}\u{303}\u{323}",
        ],
        languages: &[Language::Vietnamese],
    },
    Page {
        name: "АБВ",
        rows: &["йцукенгшщз", "хъфывапрол", "джэячсмить", "бюё"],
        languages: &[Language::Russian],
    },
    Page {
        name: "कखग",
        rows: &[
            "कखगघङचछजझञ",
            "टठडढणतथदधन",
            "पफबभमयरलवश",
            "षसहळ\u{93e}\u{93f}\u{947}\u{94b}\u{902}\u{94d}",
        ],
        languages: &[Language::Hindi, Language::Marathi],
    },
    Page {
        name: "अआइ",
        rows: &[
            "अआइईउऊऋएऐओ",
            "औऑ\u{93e}\u{93f}\u{940}\u{941}\u{942}\u{943}\u{945}\u{947}",
            "\u{948}\u{949}\u{94b}\u{94c}\u{901}\u{902}\u{903}\u{93c}\u{94d}",
            "०१२३४५६७८९",
        ],
        languages: &[Language::Hindi, Language::Marathi],
    },
    Page {
        name: "কখগ",
        rows: &[
            "কখগঘঙচছজঝঞ",
            "টঠডঢণতথদধন",
            "পফবভমযরলশষ",
            "সহ\u{9dc}\u{9dd}\u{9df}\u{9ce}\u{9be}\u{9bf}\u{9c7}\u{9cd}",
        ],
        languages: &[Language::Bengali],
    },
    Page {
        name: "অআই",
        rows: &[
            "অআইঈউঊঋএঐও",
            "ঔ\u{9be}\u{9bf}\u{9c0}\u{9c1}\u{9c2}\u{9c3}\u{9c7}\u{9c8}\u{9cb}",
            "\u{9cc}\u{982}\u{983}\u{981}\u{9cd}",
            "০১২৩৪৫৬৭৮৯",
        ],
        languages: &[Language::Bengali],
    },
    Page {
        name: "கஙச",
        rows: &[
            "கஙசஞடணதநபம",
            "யரலவழளறனஜஷ",
            "ஸஹ\u{bcd}\u{bbe}\u{bbf}\u{bc0}\u{bc1}\u{bc2}\u{bc6}\u{bc7}",
            "\u{bc8}\u{bca}\u{bcb}\u{bcc}",
        ],
        languages: &[Language::Tamil],
    },
    Page {
        name: "அஆஇ",
        rows: &["அஆஇஈஉஊஎஏஐஒ", "ஓஔஃ"],
        languages: &[Language::Tamil],
    },
    Page {
        name: "కఖగ",
        rows: &[
            "కఖగఘఙచఛజఝఞ",
            "టఠడఢణతథదధన",
            "పఫబభమయరలవశ",
            "షసహళఱ\u{c3e}\u{c3f}\u{c41}\u{c02}\u{c4d}",
        ],
        languages: &[Language::Telugu],
    },
    Page {
        name: "అఆఇ",
        rows: &[
            "అఆఇఈఉఊఋఎఏఐ",
            "ఒఓఔ\u{c3e}\u{c3f}\u{c40}\u{c41}\u{c42}\u{c43}\u{c46}",
            "\u{c47}\u{c48}\u{c4a}\u{c4b}\u{c4c}\u{c02}\u{c03}\u{c01}\u{c4d}",
        ],
        languages: &[Language::Telugu],
    },
    Page {
        name: "あいう",
        rows: &[
            "あいうえおかきくけこ",
            "さしすせそたちつてと",
            "なにぬねのはひふへほ",
            "まみむめもやゆよわを",
            "らりるれろんー゛゜小",
        ],
        languages: &[Language::Japanese],
    },
    Page {
        name: "アイウ",
        rows: &[
            "アイウエオカキクケコ",
            "サシスセソタチツテト",
            "ナニヌネノハヒフヘホ",
            "マミムメモヤユヨワヲ",
            "ラリルレロンー゛゜小",
        ],
        languages: &[Language::Japanese],
    },
    Page {
        name: "!?&",
        rows: &["!?,.;:'\"()", "&+-*/=_#@%", "…–’„“”«»°€"],
        languages: &[],
    },
    // Letters of other languages that occur in names and songs.
    Page {
        name: "ŁŠŽ",
        rows: &["ąćčďęěłńňó", "řśšťůýźžőű", "șțăāēīūļņģ"],
        languages: &[],
    },
    Page {
        name: "ΑΒΓ",
        rows: &["αβγδεζηθικ", "λμνξοπρστυ", "φχψωάέήίόύ", "ώς"],
        languages: &[],
    },
];

/// The letters that take a Vietnamese tone, each before its five forms with the
/// tones in the order of the keys.
const TONES: [&str; 12] = [
    "aàáảãạ",
    "ăằắẳẵặ",
    "âầấẩẫậ",
    "eèéẻẽẹ",
    "êềếểễệ",
    "iìíỉĩị",
    "oòóỏõọ",
    "ôồốổỗộ",
    "ơờớởỡợ",
    "uùúủũụ",
    "ưừứửữự",
    "yỳýỷỹỵ",
];
const TONE_KEYS: [char; 5] = ['\u{300}', '\u{301}', '\u{309}', '\u{303}', '\u{323}'];

/// Small letters of hiragana follow or precede their large ones.
const SMALL: &str = "あぁいぃうぅえぇおぉつっやゃゆゅよょわゎ";
/// From a hiragana to the same katakana.
const KATAKANA: u32 = 0x60;

/// What a key writes into the open field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    /// The letter before it is taken away first.
    pub replaces: bool,
    pub letter: char,
}

#[derive(Clone, Debug)]
pub struct ScreenKeyboard {
    /// Alphabet pages in language order. The numeric keypad has none.
    order: Vec<usize>,
    page: usize,
    row: usize,
    column: usize,
    capitals: bool,
}

impl ScreenKeyboard {
    pub fn new(language: Language) -> Self {
        let own = |page: &usize| PAGES[*page].languages.contains(&language);
        let (mut order, others): (Vec<_>, Vec<_>) = (0..PAGES.len()).partition(own);
        order.extend(others);
        Self {
            order,
            page: 0,
            // The first letter, not the first digit.
            row: usize::from(begins_with_digits(language)),
            column: 0,
            capitals: false,
        }
    }

    /// The editor accepts both decimal marks in every language.
    pub fn numbers() -> Self {
        Self {
            order: Vec::new(),
            page: 0,
            row: 0,
            column: 0,
            capitals: false,
        }
    }

    fn page(&self) -> &'static Page {
        self.order.get(self.page).map_or(&NUMBERS, |&at| &PAGES[at])
    }

    fn row_len(&self, row: usize) -> usize {
        self.page().rows[row].chars().count()
    }

    /// Up, down, left and right run around the edges.
    pub fn go(&mut self, columns: i32, rows: i32) {
        let turn = |at: usize, by: i32, count: usize| {
            (at as i64 + i64::from(by)).rem_euclid(count as i64) as usize
        };
        self.row = turn(self.row, rows, self.page().rows.len());
        let len = self.row_len(self.row);
        self.column = turn(self.column.min(len - 1), columns, len);
    }

    pub fn change_page(&mut self, by: i32) {
        let count = self.order.len() as i64;
        if count == 0 {
            return;
        }
        self.page = (self.page as i64 + i64::from(by)).rem_euclid(count) as usize;
        self.row = self.row.min(self.page().rows.len() - 1);
        self.column = self.column.min(self.row_len(self.row) - 1);
    }

    pub fn change_case(&mut self) {
        self.capitals ^= true;
    }

    fn key(&self, row: usize, column: usize) -> char {
        let key = self.page().rows[row].chars().nth(column).unwrap_or(' ');
        if self.capitals {
            // Letters whose capital is more than one stay as they are.
            let mut large = key.to_uppercase();
            match (large.next(), large.next()) {
                (Some(large), None) => large,
                _ => key,
            }
        } else {
            key
        }
    }

    /// What the selected key writes behind `last`. `None` for a sign that does
    /// not fit there.
    pub fn press(&self, last: Option<char>) -> Option<Written> {
        let key = self.key(self.row, self.column);
        let changes = TONE_KEYS.contains(&key) || matches!(key, '゛' | '゜' | '小');
        if changes {
            let letter = changed(last?, key)?;
            return Some(Written {
                replaces: true,
                letter,
            });
        }
        // Vowel signs and the like need a letter before them.
        if is_mark(key) && last.is_none_or(char::is_whitespace) {
            return None;
        }
        Some(Written {
            replaces: false,
            letter: key,
        })
    }
}

fn begins_with_digits(language: Language) -> bool {
    !PAGES.iter().any(|page| page.languages.contains(&language))
}

/// The letter with this sign, or without it if it had it already.
fn changed(letter: char, sign: char) -> Option<char> {
    if let Some(tone) = TONE_KEYS.iter().position(|key| *key == sign) {
        let small = letter.to_lowercase().next()?;
        let row = TONES.iter().find(|row| row.contains(small))?;
        let now = row.chars().position(|form| form == small)?;
        let wanted = if now == tone + 1 { 0 } else { tone + 1 };
        let form = row.chars().nth(wanted)?;
        return if small == letter {
            Some(form)
        } else {
            form.to_uppercase().next()
        };
    }
    let code = letter as u32;
    let katakana = (0x30a1..=0x30f6).contains(&code);
    let back = if katakana { KATAKANA } else { 0 };
    let plain = char::from_u32(code - back)?;
    let new = match sign {
        '小' => {
            let at = SMALL.chars().position(|small| small == plain)?;
            SMALL.chars().nth(at ^ 1)
        }
        _ => voiced(plain, sign),
    }?;
    char::from_u32(new as u32 + back)
}

/// Hiragana with one of the two voicing signs. Unvoiced and voiced letters stand
/// behind each other in Unicode, in the H row with a third one.
fn voiced(letter: char, sign: char) -> Option<char> {
    const PAIRS: &str = "かがきぎくぐけげこごさざしじすずせぜそぞただちぢつづてでとどうゔ";
    const TRIPLES: &str = "はばぱひびぴふぶぷへべぺほぼぽ";
    if let Some(at) = TRIPLES.chars().position(|own| own == letter) {
        let wanted = if sign == '゛' { 1 } else { 2 };
        let form = if at % 3 == wanted { 0 } else { wanted };
        return TRIPLES.chars().nth(at / 3 * 3 + form);
    }
    if sign == '゜' {
        return None;
    }
    let at = PAIRS.chars().position(|own| own == letter)?;
    PAIRS.chars().nth(at ^ 1)
}

/// Signs of the Indian scripts that stand at a letter.
fn is_mark(ch: char) -> bool {
    matches!(ch as u32,
        0x900..=0x903 | 0x93a..=0x93c | 0x93e..=0x94f
        | 0x981..=0x983 | 0x9bc | 0x9be..=0x9cd
        | 0xbbe..=0xbcd
        | 0xc00..=0xc03 | 0xc3e..=0xc4d)
}

/// What stands on a key. A mark alone would hang beside a dotted circle.
fn caption(key: char) -> String {
    let base = match key as u32 {
        0x300..=0x323 => 'a',
        0x900..=0x97f if is_mark(key) => 'क',
        0x980..=0x9ff if is_mark(key) => 'ক',
        0xb80..=0xbff if is_mark(key) => 'க',
        0xc00..=0xc7f if is_mark(key) => 'క',
        _ => return key.into(),
    };
    match changed(base, key) {
        Some(letter) => letter.into(),
        None => [base, key].into_iter().collect(),
    }
}

/// Draw the keyboard over the lower part of the screen, with `text`, which is
/// in the open field.
pub fn draw(
    keyboard: &ScreenKeyboard,
    written: &str,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let s = viewport_scale(w, h);
    let page = keyboard.page();
    let (key_w, key_h, gap) = (58.0 * s, 42.0 * s, 6.0 * s);
    let numeric = keyboard.order.is_empty();
    let columns = if numeric { 6.0 } else { 10.0 };
    let width = columns * (key_w + gap) - gap + 48.0 * s;
    let height = page.rows.len() as f32 * (key_h + gap) + 112.0 * s;
    let panel = Rect::new((w - width) / 2.0, h - height - 14.0 * s, width, height);
    let (x, y) = (panel.x + 24.0 * s, panel.y + 14.0 * s);
    let inner = width - 48.0 * s;
    let radius = 18.0 * s;
    list.rrect(panel.x, panel.y, panel.w, panel.h, radius, SURFACE);
    list.rrect_stroke(panel.x, panel.y, panel.w, panel.h, radius, s, PANEL_BORDER);

    // The text, whose end matters, and the alphabet with its two neighbors.
    let font = FontSpec::body(24.0 * s);
    let room = inner * 0.6;
    let mut end = format!("{written}|");
    while text.measure(&end, font, None).0 > room && end.chars().count() > 2 {
        end.remove(0);
    }
    label(text, gpu, list, &end, x, y, font, TEXT, room);
    let near = |by: usize| {
        if numeric {
            ""
        } else {
            PAGES[keyboard.order[(keyboard.page + by) % PAGES.len()]].name
        }
    };
    let small = FontSpec::body(17.0 * s);
    let names = [
        (near(PAGES.len() - 1), TEXT_DIM),
        (page.name, ACCENT),
        (near(1), TEXT_DIM),
    ];
    let mut right = x + inner;
    for (name, ink) in names.into_iter().rev() {
        let width = text.measure(name, small, None).0;
        right -= width;
        label(
            text,
            gpu,
            list,
            name,
            right,
            y + 5.0 * s,
            small,
            ink,
            width + 1.0,
        );
        right -= 16.0 * s;
    }

    let top = y + 44.0 * s;
    for (row, keys) in page.rows.iter().enumerate() {
        for column in 0..keys.chars().count() {
            let r = Rect::new(
                x + column as f32 * (key_w + gap),
                top + row as f32 * (key_h + gap),
                key_w,
                key_h,
            );
            let chosen = (row, column) == (keyboard.row, keyboard.column);
            let (start, stop) = if chosen {
                (ACCENT, ACCENT.lerp(ACCENT_HOT, 0.18))
            } else {
                (SURFACE_SOFT, SURFACE)
            };
            list.gradient(r.x, r.y, r.w, r.h, 9.0 * s, start, stop, true);
            let caption = caption(keyboard.key(row, column));
            let (shown, font) = fit(text, &caption, FontSpec::body(22.0 * s), r.w * 0.8, 0.5);
            let (cw, ch) = text.measure(&shown, font, None);
            let ink = if chosen { SCRIM } else { TEXT };
            let (cx, cy) = (r.centerx() - cw / 2.0, r.centery() - ch / 2.0);
            text.draw(
                &gpu.device,
                &gpu.queue,
                list,
                cx,
                cy,
                &shown,
                font,
                ink,
                None,
            );
        }
    }

    let help = help(numeric);
    let font = FontSpec::body(16.0 * s);
    let (shown, font) = fit(text, &help, font, inner, 0.6);
    let (hw, hh) = text.measure(&shown, font, None);
    let at = (
        panel.centerx() - hw / 2.0,
        panel.bottom() - 27.0 * s - hh / 2.0,
    );
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        at.0,
        at.1,
        &shown,
        font,
        TEXT_DIM,
        None,
    );
}

/// What the buttons do here.
fn help(numeric: bool) -> String {
    let parts = [
        (&[PadSign::South][..], "Write"),
        (&[PadSign::West], "Erase"),
        (&[PadSign::North], "Space"),
        (&[PadSign::LeftTrigger], "Capitals"),
        (&[PadSign::LeftShoulder, PadSign::RightShoulder], "Letters"),
        (&[PadSign::Start], "Done"),
        (&[PadSign::East], "Close"),
    ];
    let parts = parts
        .into_iter()
        .filter(|(_, words)| !numeric || !matches!(*words, "Space" | "Capitals" | "Letters"))
        .map(|(buttons, words)| {
            let signs = buttons.iter().filter_map(|button| pad::sign(*button));
            let signs: Vec<_> = signs.collect();
            format!("{} {}", signs.join(" "), tr(words))
        });
    parts.collect::<Vec<_>>().join("   ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tempo_keypad_always_has_ten_digits_and_both_decimal_marks() {
        let mut keys = ScreenKeyboard::numbers();
        let mut typed = String::new();
        for _ in 0..2 {
            keys.change_page(1);
            keys.change_case();
            for _ in 0..6 {
                typed.push(keys.press(None).unwrap().letter);
                keys.go(1, 0);
            }
            keys.go(0, 1);
        }
        assert_eq!(typed, "1234567890.,");
    }

    /// A keyboard whose selected key is `key`.
    fn at(key: char) -> ScreenKeyboard {
        let mut keyboard = ScreenKeyboard::new(Language::English);
        for (page, letters) in PAGES.iter().enumerate() {
            for (row, keys) in letters.rows.iter().enumerate() {
                if let Some(column) = keys.chars().position(|own| own == key) {
                    keyboard.order = (0..PAGES.len()).collect();
                    (keyboard.page, keyboard.row, keyboard.column) = (page, row, column);
                    return keyboard;
                }
            }
        }
        panic!("no key {key}");
    }

    fn write(keys: &str) -> String {
        let mut text = String::new();
        for key in keys.chars() {
            if let Some(written) = at(key).press(text.chars().last()) {
                if written.replaces {
                    text.pop();
                }
                text.push(written.letter);
            }
        }
        text
    }

    #[test]
    fn the_language_of_the_game_comes_first_and_no_page_is_lost() {
        for language in Language::ALL {
            let keyboard = ScreenKeyboard::new(language);
            let mut pages = keyboard.order.clone();
            pages.sort_unstable();
            assert_eq!(pages, (0..PAGES.len()).collect::<Vec<_>>());
            let own = PAGES.iter().any(|page| page.languages.contains(&language));
            assert_eq!(keyboard.page().languages.contains(&language), own);
            assert!(own || keyboard.page().name == LATIN.name);
            // It begins on a letter.
            assert!(keyboard.key(keyboard.row, keyboard.column).is_alphabetic());
        }
    }

    #[test]
    fn every_key_is_reached_and_the_edges_lead_around() {
        let mut keyboard = ScreenKeyboard::new(Language::Russian);
        for _ in PAGES {
            keyboard.row = 0;
            keyboard.column = 0;
            keyboard.go(-1, -1);
            let rows = keyboard.page().rows.len();
            assert_eq!(keyboard.row, rows - 1);
            assert_eq!(keyboard.column, keyboard.row_len(rows - 1) - 1);
            keyboard.go(0, 1);
            assert_eq!(keyboard.row, 0);
            keyboard.column = keyboard.row_len(0) - 1;
            keyboard.go(1, 0);
            assert_eq!(keyboard.column, 0);
            for row in keyboard.page().rows {
                assert!((1..=10).contains(&row.chars().count()), "{row}");
            }
            // From a long row into a short one.
            keyboard.column = keyboard.row_len(0) - 1;
            keyboard.go(0, -1);
            assert!(keyboard.column < keyboard.row_len(keyboard.row));
            keyboard.change_page(1);
            assert!(keyboard.column < keyboard.row_len(keyboard.row));
        }
        assert_eq!(keyboard.page, 0);
    }

    #[test]
    fn capitals_are_single_letters() {
        let mut keyboard = at('é');
        keyboard.change_case();
        assert_eq!(keyboard.press(None).unwrap().letter, 'É');
        let mut keyboard = at('ß');
        keyboard.change_case();
        assert_eq!(keyboard.press(None).unwrap().letter, 'ß');
    }

    #[test]
    fn vietnamese_tones_change_the_letter() {
        assert_eq!(write("vie\u{323}t"), "viẹt");
        assert_eq!(write("vi\u{ea}\u{323}t"), "việt");
        assert_eq!(write("nh\u{1b0}\u{303}ng"), "những");
        // Another tone replaces the first one, and the same one goes away.
        assert_eq!(write("a\u{300}\u{301}"), "á");
        assert_eq!(write("a\u{300}\u{300}"), "a");
        assert_eq!(write("\u{300}b\u{300}"), "b");
        assert_eq!(changed('Ê', '\u{301}'), Some('Ế'));
        for row in TONES {
            assert_eq!(row.chars().count(), TONE_KEYS.len() + 1, "{row}");
        }
    }

    #[test]
    fn japanese_signs_change_the_letter() {
        assert_eq!(write("か゛き゛く"), "がぎく");
        assert_eq!(write("は゜ひ゛"), "ぱび");
        assert_eq!(write("は゛゜"), "ぱ");
        assert_eq!(
            write("がっこう".replace("がっ", "か゛つ小").as_str()),
            "がっこう"
        );
        assert_eq!(write("ハ゜ーテ小"), "パーテ");
        assert_eq!(write("シ゛ヤ小ス゛"), "ジャズ");
        assert_eq!(write("ん゛"), "ん");
    }

    #[test]
    fn marks_need_a_letter() {
        assert_eq!(write("\u{93f}"), "");
        assert_eq!(write("ह\u{93f}न\u{94d}द\u{940}"), "हिन्दी");
        assert_eq!(write("த\u{bae}\u{bbf}ழ\u{bcd}"), "தமிழ்");
        for page in &PAGES {
            for key in page.rows.iter().flat_map(|row| row.chars()) {
                assert!(!caption(key).contains('\u{25cc}') && !caption(key).is_empty());
            }
        }
    }

    #[test]
    fn the_embedded_fonts_have_all_keys() {
        let mut text = TextRenderer::embedded_only();
        for page in &PAGES {
            for key in page.rows.iter().flat_map(|row| row.chars()) {
                let caption = caption(key);
                let known = text.has_glyphs(&caption, FontSpec::body(22.0));
                assert!(known, "{} {caption} {:x}", page.name, key as u32);
            }
        }
    }
}
