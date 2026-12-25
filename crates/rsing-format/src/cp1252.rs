//! Text helpers of the parser: CP1252 and CP1250 in both directions, and the
//! shortening and quoting of lines in warnings.

/// Decode a CP1252 byte slice. Undefined 0x80–0x9F bytes map to their C1
/// control char.
pub fn decode_cp1252(data: &[u8]) -> String {
    data.iter().map(|&b| cp1252_char(b)).collect()
}

fn cp1252_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => b as char,
    }
}

/// The upper half of CP1250, one character per byte from 0x80 on. Undefined
/// bytes map to their C1 control char, as for CP1252.
const CP1250_UPPER: &str = "\
€\u{81}‚\u{83}„…†‡\u{88}‰Š‹ŚŤŽŹ\u{90}‘’“”•–—\u{98}™š›śťžź\
\u{a0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{ad}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľż\
ŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢß\
ŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";

/// Decode a CP1250 byte slice, the Windows code page of Central Europe.
pub fn decode_cp1250(data: &[u8]) -> String {
    let upper: Vec<char> = CP1250_UPPER.chars().collect();
    data.iter()
        .map(|&b| {
            if b < 0x80 {
                b as char
            } else {
                upper[usize::from(b - 0x80)]
            }
        })
        .collect()
}

/// The reverse of [`decode_cp1252`]; `None` if a character has no byte there.
/// Undefined bytes survive, because they are C1 control characters in between.
pub fn encode_cp1252(text: &str) -> Option<Vec<u8>> {
    encode(text, cp1252_char)
}

/// The reverse of [`decode_cp1250`]; `None` if a character has no byte there.
pub fn encode_cp1250(text: &str) -> Option<Vec<u8>> {
    let upper: Vec<char> = CP1250_UPPER.chars().collect();
    encode(text, |byte| upper[usize::from(byte - 0x80)])
}

fn encode(text: &str, upper: impl Fn(u8) -> char) -> Option<Vec<u8>> {
    text.chars()
        .map(|c| match u8::try_from(c) {
            Ok(byte) if byte < 0x80 => Some(byte),
            _ => (0x80..=0xFF).find(|&byte| upper(byte) == c),
        })
        .collect()
}

/// The first 60 characters (not bytes) of a text.
pub fn py_trunc(s: &str) -> String {
    s.chars().take(60).collect()
}

/// Quote a string for a warning, in the style of Python's `repr()`: single
/// quotes, or double quotes around a text that contains only single ones. The
/// golden fixtures contain warnings in this form. Backslashes, line breaks and
/// tabs are escaped; other non-printable characters stay as they are.
pub fn py_repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cp1250_covers_the_whole_upper_half() {
        assert_eq!(CP1250_UPPER.chars().count(), 128);
        assert_eq!(
            decode_cp1250(b"\x80 \x8a\x9a \xa5\xb9 \xd8\xf8 \xff\x81z"),
            "€ Šš Ąą Řř ˙\u{81}z"
        );
    }

    #[test]
    fn every_byte_survives_both_code_pages() {
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(encode_cp1252(&decode_cp1252(&all)), Some(all.clone()));
        assert_eq!(encode_cp1250(&decode_cp1250(&all)), Some(all));
    }

    #[test]
    fn a_character_outside_the_code_page_has_no_encoding() {
        assert_eq!(encode_cp1252("ř"), None);
        assert_eq!(encode_cp1250("ñ"), None);
        // U+0080 looks like a byte, but byte 0x80 is the euro sign.
        assert_eq!(encode_cp1252("\u{80}"), None);
    }
}
