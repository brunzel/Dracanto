//! The document of the editor and the parser of the game have to agree about
//! every chart, and a chart that nobody edits has to stay as it is. Checked with
//! the fixtures, with generated charts and, on request, with a
//! real library.

use std::fmt::Display;

use rsing_format::cp1252::{decode_cp1250, decode_cp1252, encode_cp1250, encode_cp1252};
use rsing_format::{
    parse_song, parse_song_bytes, ChartDoc, DocError, EditLine, EditNote, Layout, Line, NoteType,
    Song, Voice,
};

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % limit
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}

/// Names a generated chart when a test fails; costs nothing before.
struct Label<'a>(usize, &'a [u8]);

impl Display for Label<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "chart {}: {:?}", self.0, String::from_utf8_lossy(self.1))
    }
}

// --------------------------------------------------------------- comparison

/// The lines of every singer. Notes before the first marker belong to the first
/// one, and the lines of player sections are in time order.
fn sung(song: &Song) -> Vec<Vec<&Line>> {
    let first = song.lines.iter().chain(&song.p1_lines).collect();
    let mut voices: Vec<Vec<&Line>> = vec![first, song.p2_lines.iter().collect()];
    if song.is_duet() {
        for voice in &mut voices {
            voice.sort_by(|a, b| a.start_beat().total_cmp(&b.start_beat()));
        }
    }
    voices.retain(|voice| !voice.is_empty());
    voices
}

/// What the game shows of a lyric: no spaces around it and no `~` beside text.
fn shown(text: &str) -> String {
    let letters: String = text.chars().filter(|c| *c != '~').collect();
    match letters.trim() {
        "" if text.contains('~') => "~".to_string(),
        letters => letters.to_string(),
    }
}

/// Compare every note and phrase end of a document with the parsed song.
fn assert_same_notes(doc: &ChartDoc, song: &Song, chart: &dyn Display) {
    let voices = sung(song);
    assert_eq!(doc.voices.len(), voices.len(), "voices of {chart}");
    for (voice, lines) in doc.voices.iter().zip(voices) {
        assert_eq!(voice.lines.len(), lines.len(), "lines of {chart}");
        for (at, (own, line)) in voice.lines.iter().zip(&lines).enumerate() {
            assert_eq!(own.notes.len(), line.notes.len(), "notes of {chart}");
            for (own, note) in own.notes.iter().zip(&line.notes) {
                assert_eq!(own.kind, note.note_type, "{chart}");
                assert_eq!(own.start as f64, note.start_beat, "{chart}");
                assert_eq!(own.length as f64, note.length, "{chart}");
                assert_eq!(own.pitch, note.pitch, "{chart}");
                assert_eq!(shown(&own.text), note.text, "{chart}");
            }
            let next = voice.lines.get(at + 1).map(|next| next.start);
            let end = next.or(voice.end);
            // A line that only a marker or the end of the file closes ends with
            // its last note. The parser says 0.0 in some of these cases.
            let open = end.is_none() || end == own.end();
            let end = end.or(own.end()).unwrap() as f64;
            assert!(
                line.end_beat == end || (open && line.end_beat == 0.0),
                "line {at} ends at {} instead of {end}: {chart}",
                line.end_beat
            );
        }
    }
}

fn assert_same_tags(doc: &ChartDoc, song: &Song, chart: &dyn Display) {
    let meta = &song.metadata;
    let text = |name| doc.tag(name).map(str::to_string);
    assert_eq!(text("title").unwrap_or_default(), meta.title, "{chart}");
    assert_eq!(text("Artist").unwrap_or_default(), meta.artist, "{chart}");
    assert_eq!(text("VIDEO"), meta.video, "{chart}");
    assert_eq!(text("COVER"), meta.cover, "{chart}");
    assert_eq!(text("COMMENT"), meta.comment, "{chart}");
    assert_eq!(doc.bpm(), meta.bpm, "{chart}");
    assert_eq!(doc.gap_ms() as i64, meta.gap_ms, "{chart}");
    assert_eq!(doc.video_gap(), meta.video_gap, "{chart}");
    assert_eq!(doc.preview_start(), meta.preview_start, "{chart}");
    assert_eq!(doc.medley_start_beat(), meta.medley_start_beat, "{chart}");
    assert_eq!(doc.medley_end_beat(), meta.medley_end_beat, "{chart}");
    assert_eq!(doc.relative(), meta.relative, "{chart}");
}

/// Whether relative beats count for a line of the body or at the end of the
/// file. Other `#RELATIVE` tags are kept like everything else.
fn uses_relative(chart: &str) -> bool {
    let mut relative = false;
    for line in chart.split(['\n', '\r']).map(str::trim_end) {
        match line.split_once(':') {
            _ if line == "E" => break,
            Some((name, value)) if name.trim().eq_ignore_ascii_case("#RELATIVE") => {
                let value = value.trim().to_lowercase();
                relative = ["yes", "true", "1", "on"].contains(&value.as_str());
            }
            _ if relative && line.starts_with([':', '*', 'F', 'R', 'G', '-', 'B']) => return true,
            _ => {}
        }
    }
    relative
}

/// All checks for a chart that nobody edits. `expanded` is the same chart
/// without `P3` and with a marker before every note.
fn check_unedited(data: &[u8], expanded: &Song, chart: &dyn Display) -> ChartDoc {
    let doc = ChartDoc::parse(data).unwrap_or_else(|error| panic!("{error}: {chart}"));
    let song = parse_song_bytes(data);
    assert_same_notes(&doc, expanded, chart);
    assert_same_notes(&doc, &song, chart);
    assert_same_tags(&doc, &song, chart);

    let absolute = doc.to_bytes(Layout::Absolute);
    let text = rsing_format::decode_song_bytes(data);
    let both = text.split(['\n', '\r']).any(|l| l.trim_end() == "P3");
    if !both && !uses_relative(&text) {
        assert!(absolute == data, "bytes changed: {chart}");
    }
    let saved = ChartDoc::parse(&absolute).unwrap();
    assert_eq!(saved.voices, doc.voices, "{chart}");
    assert!(!saved.relative(), "{chart}");
    // The check judges the file that is written, not the one that was read.
    for layout in [Layout::Absolute, Layout::Relative] {
        let saved = ChartDoc::parse(&doc.to_bytes(layout)).unwrap();
        let problems = saved.check(Layout::Absolute);
        assert_eq!(doc.check(layout), problems, "{layout:?} {chart}");
    }
    let game = doc.to_song();
    assert_eq!(game, parse_song_bytes(&absolute));
    let spaces = |song: &Song| -> Vec<bool> {
        let voices = sung(song);
        let notes = voices.iter().flatten().flat_map(|line| &line.notes);
        notes.map(|note| note.space_before).collect()
    };
    assert_eq!(spaces(&game), spaces(expanded), "{chart}");
    let mut meta = song.metadata.clone();
    meta.relative = false;
    assert_eq!(game.metadata, meta, "{chart}");
    doc
}

/// Voices as they read after saving: no empty lines, the first line starts with
/// its first note, and in a file with player sections (`sorted`) the lines are
/// in time order, each with the phrase end behind it. A phrase end at the last
/// note says nothing, because a marker or the end of the file does the same.
fn readable(voices: &[Voice], sorted: bool) -> Vec<Voice> {
    let mut read = Vec::new();
    for voice in voices {
        let lines = voice.lines.iter().filter(|line| !line.notes.is_empty());
        let mut lines: Vec<EditLine> = lines.cloned().collect();
        let starts = lines.iter().skip(1).map(|line| Some(line.start));
        let ends: Vec<Option<i64>> = starts.chain([voice.end]).collect();
        let mut pairs: Vec<_> = lines.drain(..).zip(ends).collect();
        if sorted {
            pairs.sort_by_key(|(line, _)| line.notes[0].start);
        }
        let mut before = None;
        for (mut line, end) in pairs {
            line.start = before.unwrap_or(line.notes[0].start);
            let last_note = line.end().unwrap();
            before = Some(end.unwrap_or(last_note));
            lines.push(line);
        }
        let last_note = lines.last().and_then(EditLine::end);
        if !lines.is_empty() {
            let mut voice = Voice::new(lines);
            voice.end = before.filter(|end| Some(*end) != last_note);
            read.push(voice);
        }
    }
    read
}

/// Whether notes stand behind a player marker.
fn has_sections(chart: &[u8]) -> bool {
    let text = rsing_format::decode_song_bytes(chart);
    let markers = ["P1", "P2", "P3", "P 1", "P\t2"];
    let lines = text.split(['\n', '\r']);
    let body = lines.take_while(|line| line.trim_end() != "E");
    let behind: Vec<&str> = body
        .skip_while(|line| !markers.contains(&line.trim_end()))
        .collect();
    !parse_song(&behind.join("\n")).all_notes().is_empty()
}

// ---------------------------------------------------------------- generator

#[derive(Clone, Copy, PartialEq)]
enum Code {
    Ascii,
    Utf8,
    Cp1252,
    Cp1250,
}

struct Generated {
    data: Vec<u8>,
    expanded: Song,
    /// Relative beats from the first to the last note, without markers and
    /// medley tags: `Layout::Relative` must not change it.
    stays_relative: bool,
}

struct Generator {
    random: Random,
    code: Code,
    /// Counts the lines that the game skips, so that each one is unique.
    unknown: usize,
}

impl Generator {
    fn letter(&mut self) -> String {
        if self.random.chance(80) {
            return self
                .random
                .pick(&["a", "o", "la", "E", "P1", "-", "~", "#", "'"])
                .into();
        }
        let byte = [0x80 + self.random.below(128) as u8];
        match self.code {
            Code::Ascii => "x".into(),
            Code::Utf8 => {
                let all = [
                    "é", "ř", "日", "\u{a0}", "\u{85}", "\u{3000}", "🎤", "\u{feff}",
                ];
                self.random.pick(&all).into()
            }
            Code::Cp1252 => decode_cp1252(&byte),
            Code::Cp1250 => decode_cp1250(&byte),
        }
    }

    fn lyric(&mut self) -> String {
        let mut text = String::new();
        for _ in 0..self.random.below(4) {
            text += self.random.pick(&["", "", " ", "  ", "\t"]);
            text += &self.letter();
        }
        text + self.random.pick(&["", "", "", " ", "   "])
    }

    fn number(&mut self) -> i64 {
        self.random.below(60) as i64 - 5
    }

    /// The same number in one of the spellings that the parser accepts.
    fn spelled(&mut self, number: i64) -> String {
        match self.random.below(30) {
            0 => format!("{number}.0"),
            1 => format!("{number},00"),
            2 if number >= 0 => format!("+{number}"),
            3 if number >= 0 => format!("00{number}"),
            4 => format!("{number}e0"),
            _ => number.to_string(),
        }
    }

    fn note(&mut self) -> String {
        let kind = self.random.pick(&[":", ":", ":", "*", "F", "R", "G"]);
        let gap = |random: &mut Random| random.pick(&[" ", " ", " ", " ", " ", "  ", "\t"]);
        let (start, length) = (self.number(), self.number());
        let mut line = kind.to_string();
        line += gap(&mut self.random);
        line += &self.spelled(start);
        line += gap(&mut self.random);
        line += &self.spelled(length);
        line += gap(&mut self.random);
        line += &match self.random.below(20) {
            0 => "z9".to_string(),
            1 => "4.5".to_string(),
            2 => "+3".to_string(),
            3 => "99999999999".to_string(),
            _ => self.number().to_string(),
        };
        if self.random.chance(95) {
            line += self.random.pick(&[" ", " ", " ", " ", "\t"]);
            line += &self.lyric();
        }
        line
    }

    fn phrase_end(&mut self) -> String {
        let beat = self.number();
        match self.random.below(8) {
            0 => format!("-{beat}"),
            1 => format!("-  {beat} "),
            2 => format!("- {beat}.0"),
            3 | 4 => format!("- {beat} {}", self.number()),
            _ => format!("- {beat}"),
        }
    }

    /// Something the game skips.
    fn skipped(&mut self) -> String {
        self.unknown += 1;
        let n = self.unknown;
        match self.random.below(9) {
            0 => String::new(),
            1 => "  \t".to_string(),
            2 => format!("B {} 1{n},5", self.number()),
            3 => format!("x unknown {n}"),
            4 => format!(":{n} 2 3 glued"),
            5 => format!(": 1e{} 2 0 far away", 100 + n),
            6 => format!("#no colon {n}"),
            7 => format!("P0 {n}"),
            _ => format!(" - {n}"),
        }
    }

    fn section(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        for _ in 0..self.random.below(14) {
            let line = match self.random.below(10) {
                0..=5 => self.note(),
                6 | 7 => self.phrase_end(),
                8 => self.skipped(),
                _ if self.random.chance(20) => "#COMMENT:in the body".to_string(),
                _ => self.note(),
            };
            lines.push(line);
        }
        lines
    }

    /// In all spellings that the game accepts.
    fn relative_tag(&mut self) -> String {
        if self.random.chance(70) {
            return "#RELATIVE:yes".into();
        }
        let others = [
            "#Relative: YES ",
            "#RELATIVE:true",
            "#RELATIVE:1",
            "#relative:On",
        ];
        self.random.pick(&others).into()
    }

    /// `#RELATIVE` may even change between the notes, and more than once.
    fn toggle(&mut self, lines: &mut Vec<String>) {
        for _ in 0..1 + self.random.below(3) {
            let at = self.random.below(lines.len() + 1);
            let tag = match self.random.chance(50) {
                true => self.relative_tag(),
                false => "#RELATIVE:no".to_string(),
            };
            lines.insert(at, tag);
        }
    }

    fn header(&mut self, relative: bool, medley: bool) -> Vec<String> {
        let mut lines = vec![format!("#TITLE:T{}", self.letter())];
        lines.push(format!("#Artist : {} ", self.letter()));
        lines.push(
            self.random
                .pick(&["#BPM:300", "#BPM: 298,37", "#bpm:120.50"])
                .into(),
        );
        let other = self
            .random
            .pick(&["#RELATIVE:no", "#RELATIVE:0", "#Relative:"]);
        for optional in [
            "#GAP:1500.9",
            "#MP3:a.mp3",
            "#VIDEO:",
            "#VIDEOGAP:-0,5",
            "#GAP:20",
        ]
        .into_iter()
        .chain(["#PREVIEWSTART:12.345", "#TotallyUnknown: x: y ", other])
        {
            if self.random.chance(40) && !(relative && optional == other) {
                lines.push(optional.into());
            }
        }
        if medley {
            lines.push("#MedleyStartBeat:4".into());
            lines.push("#MEDLEYENDBEAT:20".into());
        }
        if relative {
            lines.push(self.relative_tag());
        }
        if self.random.chance(20) {
            lines.push(self.skipped());
        }
        for at in 1..lines.len() {
            let other = self.random.below(at + 1);
            lines.swap(at, other);
        }
        match self.code {
            Code::Cp1250 => lines.insert(0, "#ENCODING: cp1250".into()),
            _ if self.random.chance(20) => lines.push("#ENCODING:CP1252".into()),
            _ => {}
        }
        lines
    }

    fn chart(&mut self) -> Generated {
        let codes = [Code::Ascii, Code::Utf8, Code::Cp1252, Code::Cp1250];
        self.code = codes[self.random.below(4)];
        let relative = self.random.chance(30);
        let medley = self.random.chance(30);
        let marked = self.random.chance(50);
        let toggles = self.random.chance(10);
        let mut header = self.header(relative, medley);
        if toggles && self.random.chance(50) {
            // The first line may name the encoding.
            let mut rest = header.split_off(1);
            self.toggle(&mut rest);
            header.extend(rest);
        }

        let mut lines = header.clone();
        let mut expanded = header;
        let mut early = self.section();
        if marked && self.random.chance(60) {
            early.clear();
        }
        if toggles {
            self.toggle(&mut early);
        }
        lines.extend(early.iter().cloned());
        let before_notes = expanded.len();
        expanded.extend(early);
        for _ in 0..if marked { 1 + self.random.below(5) } else { 0 } {
            let marker = self
                .random
                .pick(&["P1", "P1", "P2", "P2", "P 1", "P\t2 ", "P3"]);
            let mut section = self.section();
            // Not in `P3`, which stands twice in the expanded chart.
            if toggles && marker != "P3" && self.random.chance(50) {
                self.toggle(&mut section);
            }
            lines.push(marker.into());
            lines.extend(section.iter().cloned());
            if marker == "P3" {
                expanded.push("P1".into());
                expanded.extend(section.iter().cloned());
                expanded.push("P2".into());
            } else {
                expanded.push(marker.into());
            }
            expanded.extend(section);
        }
        if has_sections(lines.join("\n").as_bytes()) {
            expanded.insert(before_notes, "P1".into());
        }
        if self.random.chance(80) {
            lines.push(self.random.pick(&["E", "E", "E  "]).into());
            expanded.push("E".into());
            if self.random.chance(20) {
                lines.push(self.lyric());
                lines.push(": 1.5 2 3 after the end".into());
            }
        }

        let newline = self.random.pick(&["\n", "\r\n", "\r", "\r\r\n"]);
        let mixed = self.random.chance(20);
        let mut text = String::new();
        for line in &lines {
            text += line;
            text += if mixed {
                self.random.pick(&["\n", "\r\n", "\r"])
            } else {
                newline
            };
        }
        if self.random.chance(20) {
            text.truncate(text.trim_end_matches(['\n', '\r']).len());
        }
        let encode = |text: &str| match self.code {
            Code::Ascii | Code::Utf8 => text.as_bytes().to_vec(),
            Code::Cp1252 => encode_cp1252(text).unwrap(),
            Code::Cp1250 => encode_cp1250(text).unwrap(),
        };
        let mut data = encode(&text);
        let mut expanded = expanded.join("\n");
        if std::str::from_utf8(&data).is_ok() {
            // Few letters of a code page may look like UTF-8. All programs read
            // them as such.
            expanded = String::from_utf8(encode(&expanded)).unwrap();
        }
        if self.random.chance(10) {
            data.splice(0..0, [0xEF, 0xBB, 0xBF]);
        }
        let only_yes = lines.iter().any(|line| {
            let line = line.to_uppercase().replace(' ', "");
            line == "#RELATIVE:YES"
        });
        Generated {
            data,
            expanded: parse_song(&expanded),
            stays_relative: only_yes && !marked && !medley && !toggles,
        }
    }
}

fn generator(seed: u64) -> Generator {
    Generator {
        random: Random(seed),
        code: Code::Ascii,
        unknown: 0,
    }
}

// -------------------------------------------------------------------- tests

#[test]
fn unedited_fixtures_keep_their_bytes_and_agree_with_the_parser() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/songs");
    let mut charts = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let data = std::fs::read(&path).unwrap();
        let doc = check_unedited(&data, &parse_song_bytes(&data), &path.display().to_string());
        if doc.relative() {
            assert!(doc.to_bytes(Layout::Relative) == data, "{path:?}");
        }
        charts += 1;
    }
    assert!(charts >= 5, "{charts}");
}

#[test]
fn unedited_generated_charts_keep_their_bytes_and_agree_with_the_parser() {
    let mut generator = generator(1);
    let (mut charts, mut duets, mut relative) = (0, 0, 0);
    for round in 0..3_000 {
        let chart = generator.chart();
        let label = Label(round, &chart.data);
        if chart.expanded.all_notes().is_empty() {
            assert_eq!(
                ChartDoc::parse(&chart.data),
                Err(DocError::NoNotes),
                "{label}"
            );
            continue;
        }
        let doc = check_unedited(&chart.data, &chart.expanded, &label);
        if chart.stays_relative {
            assert!(doc.to_bytes(Layout::Relative) == chart.data, "{label}");
        }
        if !doc.is_duet() {
            let saved = ChartDoc::parse(&doc.to_bytes(Layout::Relative)).unwrap();
            assert_eq!(saved.voices, doc.voices, "{label}");
            assert!(saved.relative(), "{label}");
        }
        charts += 1;
        duets += usize::from(doc.is_duet());
        relative += usize::from(chart.stays_relative);
    }
    println!("{charts} charts, {duets} duets, {relative} relative");
    assert!(charts > 2_500 && duets > 800 && relative > 150);
}

/// One random edit, as crude as the public fields allow.
fn edit(doc: &mut ChartDoc, random: &mut Random) {
    if random.chance(4) {
        if doc.is_duet() {
            let gone = random.below(2);
            doc.voices.remove(gone);
        } else {
            doc.voices.push(doc.voices[0].clone());
        }
    }
    let other = doc.voices[random.below(doc.voices.len())].clone();
    let voice = random.below(doc.voices.len());
    let voice = &mut doc.voices[voice];
    if voice.lines.is_empty() {
        return;
    }
    let at = random.below(voice.lines.len());
    let count = voice.lines.len();
    let line = &mut voice.lines[at];
    let beat = random.below(100) as i64;
    if line.notes.is_empty() {
        voice.lines.remove(at);
        return;
    }
    let n = random.below(line.notes.len());
    match random.below(14) {
        0 => line.notes[n].start += 1,
        1 => line.notes[n].length = beat,
        2 => line.notes[n].pitch -= 12,
        3 => line.notes[n].kind = NoteType::RapGolden,
        4 => line.notes[n].text = random.pick(&["", " ", "neu ", "  ř", "- "]).into(),
        5 => drop(line.notes.remove(n)),
        6 => line.start = beat,
        7 => line
            .notes
            .insert(n, EditNote::new(NoteType::Normal, beat, 2, 7, "new")),
        8 => {
            let half = line.notes.split_off(n);
            voice.lines.insert(at + 1, EditLine::new(beat, half));
        }
        9 if at + 1 < count => {
            let next = voice.lines.remove(at + 1);
            voice.lines[at].notes.extend(next.notes);
        }
        10 => drop(voice.lines.remove(at)),
        11 => voice.lines.swap(at, random.below(count)),
        12 if !other.lines.is_empty() => {
            let copy = other.lines[random.below(other.lines.len())].clone();
            voice.lines.insert(at, copy);
        }
        _ => voice.end = random.chance(50).then_some(beat),
    }
}

#[test]
fn edited_charts_are_read_back_as_they_were_edited() {
    let mut generator = generator(2);
    let mut random = Random(3);
    for round in 0..1_500 {
        let chart = generator.chart();
        let Ok(original) = ChartDoc::parse(&chart.data) else {
            continue;
        };
        let mut doc = original.clone();
        for _ in 0..1 + random.below(8) {
            edit(&mut doc, &mut random);
        }
        if readable(&doc.voices, false).is_empty() {
            continue;
        }
        let label = Label(round, &chart.data);
        for layout in [Layout::Absolute, Layout::Relative] {
            let bytes = doc.to_bytes(layout);
            let saved = ChartDoc::parse(&bytes).unwrap_or_else(|e| panic!("{e}: {label}"));
            let sorted = has_sections(&bytes);
            assert_same_notes(&saved, &parse_song_bytes(&bytes), &label);
            let expected = readable(&doc.voices, sorted);
            let saved = readable(&saved.voices, false);
            assert_eq!(saved, expected, "{layout:?} {label}");
            // Whatever the game skips is still there, once and in its order.
            let skipped = |bytes: &[u8]| -> Vec<String> {
                let text = rsing_format::decode_song_bytes(bytes);
                let lines = text.split(['\n', '\r']);
                lines
                    .filter(|l| {
                        l.contains("unknown ") || l.contains("glued") || l.contains("no colon")
                    })
                    .map(str::to_string)
                    .collect()
            };
            assert_eq!(skipped(&bytes), skipped(&chart.data), "{layout:?} {label}");
        }
        // Undo.
        let relative = original.to_bytes(Layout::Relative);
        doc.voices.clone_from(&original.voices);
        assert!(doc.to_bytes(Layout::Relative) == relative, "{label}");
    }
}

#[test]
fn an_edit_and_its_reversal_restore_the_bytes() {
    let mut generator = generator(4);
    let mut random = Random(5);
    for round in 0..1_000 {
        let chart = generator.chart();
        let Ok(mut doc) = ChartDoc::parse(&chart.data) else {
            continue;
        };
        let before = doc.to_bytes(Layout::Absolute);
        let label = Label(round, &chart.data);
        let voice = random.below(doc.voices.len());
        let at = random.below(doc.voices[voice].lines.len());
        let n = random.below(doc.voices[voice].lines[at].notes.len());

        // The keys that change a value and change it back.
        let turn = |doc: &mut ChartDoc, by: i64| {
            let line = &mut doc.voices[voice].lines[at];
            line.start += by;
            let note = &mut line.notes[n];
            note.start += by;
            note.length -= by;
            note.pitch += by as i32;
        };
        turn(&mut doc, 3);
        assert_ne!(doc.to_bytes(Layout::Absolute), before, "{label}");
        turn(&mut doc, -3);
        assert!(doc.to_bytes(Layout::Absolute) == before, "{label}");

        // Cut and paste.
        let lines = &mut doc.voices[voice].lines;
        let line = lines.remove(at);
        lines.insert(at, line);
        let note = lines[at].notes.remove(n);
        lines[at].notes.insert(n, note);
        assert!(doc.to_bytes(Layout::Absolute) == before, "{label}");

        // Tags, also one that the file does not have.
        let gap = doc.gap_ms();
        doc.set_gap_ms(gap + 1000.0);
        doc.set_gap_ms(gap);
        let bpm = doc.bpm();
        doc.set_bpm(bpm * 2.0);
        doc.set_bpm(bpm);
        for name in ["VIDEOGAP", "PREVIEWSTART", "MEDLEYSTARTBEAT", "NEW"] {
            let old = doc.tag(name).map(str::to_string);
            doc.set_tag(name, Some("7".into()));
            doc.set_tag(name, None);
            doc.set_tag(name, old);
        }
        assert!(doc.to_bytes(Layout::Absolute) == before, "{label}");
    }
}

#[test]
#[ignore = "needs RSING_TEST_SONGS=<library>"]
fn a_real_library_keeps_its_bytes_and_agrees_with_the_parser() {
    fn charts(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                charts(&path, found);
            } else if path.extension().is_some_and(|e| e == "txt") {
                found.push(path);
            }
        }
    }
    let root = std::env::var_os("RSING_TEST_SONGS").expect("RSING_TEST_SONGS");
    let mut paths = Vec::new();
    charts(root.as_ref(), &mut paths);
    paths.sort();
    let (mut read, mut duets, mut refused, mut problems) = (0, 0, 0, 0);
    let mut slowest = std::time::Duration::ZERO;
    for (number, path) in paths.iter().enumerate() {
        let data = std::fs::read(path).unwrap();
        // No names in the output, only the place in the sorted list.
        let label = format!("chart {number}");
        let doc = match ChartDoc::parse(&data) {
            Ok(doc) => doc,
            Err(error) => {
                println!("{label} refused: {error}");
                refused += 1;
                continue;
            }
        };
        check_unedited(&data, &parse_song_bytes(&data), &label);
        let start = std::time::Instant::now();
        doc.to_bytes(Layout::Absolute);
        slowest = slowest.max(start.elapsed());
        read += 1;
        duets += usize::from(doc.is_duet());
        let found = doc.check(Layout::Absolute);
        if !found.is_empty() {
            println!("{label}: {} problems, first {:?}", found.len(), found[0]);
            problems += 1;
        }
    }
    println!(
        "{read} of {} charts identical ({duets} duets), {refused} refused, \
         {problems} with problems, slowest write {slowest:?}",
        paths.len()
    );
    assert!(read > 0);
}
