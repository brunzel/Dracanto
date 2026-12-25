//! The file as it was read: its lines, their endings and the encoding.

use crate::cp1252::{encode_cp1250, encode_cp1252};
use crate::parser::{decode_song_bytes, names_cp1250};

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// Where a note, a phrase end or a tag stood in the file; nothing for new ones.
/// It never counts in a comparison: two notes are equal if they say the same.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Origin(pub Option<usize>);

impl PartialEq for Origin {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct SourceLine {
    pub text: String,
    /// `\n`, `\r\n`, `\r`, or nothing at the end of the file. A chart may mix
    /// them, so every line keeps its own.
    pub ending: &'static str,
    /// `#RELATIVE` was in force here.
    pub relative: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Encoding {
    /// Nothing but ASCII, which is the same in all of them.
    Ascii,
    Utf8,
    Cp1252,
    Cp1250,
}

#[derive(Debug, PartialEq)]
pub(super) struct Source {
    pub lines: Vec<SourceLine>,
    /// The ending of new lines: the most frequent one of the file.
    pub newline: &'static str,
    encoding: Encoding,
    bom: bool,
}

impl Source {
    pub fn read(data: &[u8]) -> Self {
        let bom = data.starts_with(BOM);
        let body = data.strip_prefix(BOM).unwrap_or(data);
        // The same order as in `decode_song_bytes`.
        let encoding = if body.is_ascii() && !bom {
            Encoding::Ascii
        } else if std::str::from_utf8(body).is_ok() {
            Encoding::Utf8
        } else if names_cp1250(body) {
            Encoding::Cp1250
        } else {
            Encoding::Cp1252
        };
        let lines = split_lines(&decode_song_bytes(data));
        let count = |ending: &str| lines.iter().filter(|l| l.ending == ending).count();
        let newline = ["\r", "\r\n", "\n"]
            .into_iter()
            .max_by_key(|ending| count(ending))
            .expect("not empty");
        Self {
            newline,
            encoding,
            bom,
            lines,
        }
    }

    /// The text in the encoding of the file, or `None` if it does not fit or
    /// would be read back as something else. The second happens when an edit
    /// removes the last byte that made a CP1252 chart invalid UTF-8.
    pub fn encode(&self, text: &str) -> Option<Vec<u8>> {
        let body = match self.encoding {
            Encoding::Ascii => text.is_ascii().then(|| text.as_bytes().to_vec()),
            Encoding::Utf8 => Some(text.as_bytes().to_vec()),
            Encoding::Cp1252 => encode_cp1252(text),
            Encoding::Cp1250 => encode_cp1250(text),
        }?;
        let bytes = if self.bom {
            [BOM, &body].concat()
        } else {
            body
        };
        (decode_song_bytes(&bytes) == text).then_some(bytes)
    }
}

/// Lines as a text editor counts them. The parser splits at every `\r` and
/// `\n`, which only adds blank lines.
fn split_lines(text: &str) -> Vec<SourceLine> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (line, tail) = rest.split_at(rest.find(['\n', '\r']).unwrap_or(rest.len()));
        let ending = ["\r\n", "\n", "\r"]
            .into_iter()
            .find(|ending| tail.starts_with(ending))
            .unwrap_or("");
        rest = &tail[ending.len()..];
        lines.push(SourceLine {
            text: line.to_string(),
            ending,
            relative: false,
        });
    }
    lines
}
