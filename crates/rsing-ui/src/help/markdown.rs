//! The part of Markdown that the pages of the help use. The same files make the
//! wiki, so everything here has to look right there as well: headings,
//! paragraphs, lists, tables, notes (`>`), code blocks, pictures and, inside a
//! text, `**bold**`, `` `keys` `` and `[links](page.md#heading)`.
//!
//! A paragraph in `*...*` is small print, and a line `---` is only for the wiki.
//! `<!-- id: Name -->` before a heading gives it a second name, which does not
//! change with the language.

/// How a piece of text is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Style {
    #[default]
    Plain,
    Bold,
    /// Keys, or something that is typed literally, such as the name of a file.
    Code,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub style: Style,
    /// Where it leads.
    pub link: Option<String>,
}

pub type Spans = Vec<Span>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Its number, in a numbered list.
    pub number: Option<usize>,
    /// How many lists it is inside of, from 0.
    pub depth: usize,
    pub text: Spans,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: usize,
        text: Spans,
        /// The names under which a link finds it.
        names: Vec<String>,
    },
    Paragraph(Spans),
    List(Vec<Item>),
    Table {
        head: Vec<Spans>,
        rows: Vec<Vec<Spans>>,
    },
    /// Paragraphs that stand out.
    Note(Vec<Spans>),
    Code(Vec<String>),
    /// Small print.
    Small(Spans),
    Picture {
        /// File name without folder and ending.
        name: String,
        alt: String,
    },
}

/// Words without their style, for the search and for headings.
pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// The name of a heading in a link, as GitHub makes it.
pub fn slug(heading: &str) -> String {
    let kept = heading.chars().flat_map(char::to_lowercase);
    kept.filter_map(|c| match c {
        ' ' => Some('-'),
        c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
        _ => None,
    })
    .collect()
}

pub fn parse(source: &str) -> Vec<Block> {
    let lines: Vec<&str> = source.lines().map(str::trim_end).collect();
    let mut blocks = Vec::new();
    let mut id = None;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let start = line.trim_start();
        at += 1;
        if start.is_empty() || start == "---" {
            continue;
        }
        if let Some(comment) = start.strip_prefix("<!--") {
            let name = comment.trim_end_matches("-->").trim();
            id = name.strip_prefix("id:").map(|id| id.trim().to_string());
            continue;
        }
        if let Some(level) = heading_level(start) {
            let text = spans(start[level..].trim());
            let mut names = vec![slug(&plain(&text))];
            names.extend(id.take());
            blocks.push(Block::Heading { level, text, names });
        } else if start.starts_with("```") {
            let mut code = Vec::new();
            while at < lines.len() && !lines[at].trim_start().starts_with("```") {
                code.push(lines[at].to_string());
                at += 1;
            }
            at += 1;
            blocks.push(Block::Code(code));
        } else if start.starts_with('|') {
            let mut rows = vec![cells(start)];
            while at < lines.len() && lines[at].trim_start().starts_with('|') {
                rows.push(cells(lines[at].trim_start()));
                at += 1;
            }
            let head = rows.remove(0);
            // The line of dashes below the titles.
            if !rows.is_empty() {
                rows.remove(0);
            }
            blocks.push(Block::Table { head, rows });
        } else if start.starts_with('>') {
            let mut paragraphs = vec![String::new()];
            at -= 1;
            while let Some(line) = lines.get(at).and_then(|l| l.trim_start().strip_prefix('>')) {
                match line.trim() {
                    "" => paragraphs.push(String::new()),
                    line => join(paragraphs.last_mut().expect("one paragraph"), line),
                }
                at += 1;
            }
            let filled = paragraphs.iter().filter(|text| !text.is_empty());
            blocks.push(Block::Note(filled.map(|text| spans(text)).collect()));
        } else if let Some((name, alt)) = picture(start) {
            blocks.push(Block::Picture { name, alt });
        } else if item_start(line).is_some() {
            at -= 1;
            let mut items: Vec<(Option<usize>, usize, String)> = Vec::new();
            while at < lines.len() && !lines[at].trim().is_empty() {
                let line = lines[at];
                match (item_start(line), items.last_mut()) {
                    (Some((number, depth, text)), _) => items.push((number, depth, text.into())),
                    (None, Some((_, _, text))) => join(text, line.trim()),
                    (None, None) => unreachable!("the first line is an item"),
                }
                at += 1;
            }
            let items = items.into_iter().map(|(number, depth, text)| Item {
                number,
                depth,
                text: spans(&text),
            });
            blocks.push(Block::List(items.collect()));
        } else {
            let mut text = start.to_string();
            while at < lines.len() && continues(lines[at]) {
                join(&mut text, lines[at].trim());
                at += 1;
            }
            let small = text.strip_prefix('*').and_then(|t| t.strip_suffix('*'));
            blocks.push(match small.filter(|text| !text.starts_with('*')) {
                Some(text) => Block::Small(spans(text)),
                None => Block::Paragraph(spans(&text)),
            });
        }
    }
    blocks
}

fn join(text: &mut String, more: &str) {
    if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(more);
}

fn heading_level(line: &str) -> Option<usize> {
    let level = line.bytes().take_while(|b| *b == b'#').count();
    ((1..=4).contains(&level) && line[level..].starts_with(' ')).then_some(level)
}

/// Whether a line belongs to the paragraph above it.
fn continues(line: &str) -> bool {
    let start = line.trim_start();
    !start.is_empty()
        && !start.starts_with(['|', '>'])
        && !start.starts_with("```")
        && !start.starts_with("<!--")
        && !start.starts_with("![")
        && heading_level(start).is_none()
        && item_start(line).is_none()
}

/// Number, depth and text of a line that begins an item.
fn item_start(line: &str) -> Option<(Option<usize>, usize, &str)> {
    let text = line.trim_start();
    // Items of a list inside a list are three or four spaces in.
    let depth = (line.len() - text.len()).div_ceil(4);
    if let Some(text) = text.strip_prefix("- ") {
        return Some((None, depth, text));
    }
    let (number, text) = text.split_once(". ")?;
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| (number.parse().ok(), depth, text))
}

fn picture(line: &str) -> Option<(String, String)> {
    let (alt, rest) = line.strip_prefix("![")?.split_once("](")?;
    let path = rest.strip_suffix(')')?;
    let file = path.rsplit('/').next()?;
    let name = file.split('.').next()?;
    Some((name.into(), alt.into()))
}

fn cells(line: &str) -> Vec<Spans> {
    let line = line.trim_matches('|');
    let mut cells = vec![String::new()];
    let mut code = false;
    for c in line.chars() {
        if c == '`' {
            code = !code;
        }
        match c {
            '|' if !code => cells.push(String::new()),
            c => cells.last_mut().expect("one cell").push(c),
        }
    }
    cells.iter().map(|cell| spans(cell.trim())).collect()
}

/// The pieces of one text.
pub fn spans(source: &str) -> Spans {
    let mut out = Spans::new();
    read_spans(source, Style::Plain, None, &mut out);
    out
}

fn push(out: &mut Spans, text: &str, style: Style, link: Option<&str>) {
    if !text.is_empty() {
        let (text, link) = (text.to_string(), link.map(String::from));
        out.push(Span { text, style, link });
    }
}

fn read_spans(source: &str, style: Style, link: Option<&str>, out: &mut Spans) {
    // What is read already, but not yet in `out`.
    let mut from = 0;
    let mut at = 0;
    while let Some(c) = source[at..].chars().next() {
        // A mark without its end is an ordinary sign.
        let rest = &source[at..];
        let code = rest.strip_prefix('`').and_then(|r| r.split_once('`'));
        let bold = rest.strip_prefix("**").and_then(|r| r.split_once("**"));
        let after = if let Some((code, after)) = code {
            push(out, &source[from..at], style, link);
            push(out, code, Style::Code, link);
            after
        } else if let Some((bold, after)) = bold {
            push(out, &source[from..at], style, link);
            read_spans(bold, Style::Bold, link, out);
            after
        } else if let Some((text, goal, after)) = link_at(rest).filter(|_| link.is_none()) {
            push(out, &source[from..at], style, link);
            read_spans(text, style, Some(goal), out);
            after
        } else {
            at += c.len_utf8();
            continue;
        };
        at = source.len() - after.len();
        from = at;
    }
    push(out, &source[from..], style, link);
}

fn link_at(text: &str) -> Option<(&str, &str, &str)> {
    let inner = text.strip_prefix('[')?;
    let (text, rest) = inner.split_once("](")?;
    if text.contains('[') {
        return None;
    }
    let (target, after) = rest.split_once(')')?;
    Some((text, target, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(source: &str) -> Vec<(String, Style, Option<String>)> {
        let spans = spans(source).into_iter();
        spans.map(|s| (s.text, s.style, s.link)).collect()
    }

    #[test]
    fn a_text_has_bold_words_keys_and_links() {
        let plain = |text: &str| (text.to_string(), Style::Plain, None);
        assert_eq!(
            words("Press `Ctrl+E` or **go [on](a.md#b)**, then [`F1`](c.md)."),
            [
                plain("Press "),
                ("Ctrl+E".into(), Style::Code, None),
                plain(" or "),
                ("go ".into(), Style::Bold, None),
                ("on".into(), Style::Bold, Some("a.md#b".into())),
                plain(", then "),
                ("F1".into(), Style::Code, Some("c.md".into())),
                plain("."),
            ]
        );
        // Marks without an end, and signs that mean something elsewhere.
        for text in ["2 ** 3", "a ` b", "[1] (x)", "[a", "5 * 3 * 2"] {
            assert_eq!(words(text), [plain(text)]);
        }
        assert_eq!(spans(""), []);
    }

    #[test]
    fn links_inside_bold_text_keep_their_goal() {
        let found = words("**[Sing](singing.md)** now");
        assert_eq!(found[0].2.as_deref(), Some("singing.md"));
        assert_eq!(found[0].1, Style::Bold);
    }

    #[test]
    fn headings_have_the_names_that_github_gives_them() {
        assert_eq!(
            slug("Muted or broken microphones"),
            "muted-or-broken-microphones"
        );
        assert_eq!(slug("Töne: Höhe & Länge"), "töne-höhe--länge");
        assert_eq!(slug("Mic delay (ms)"), "mic-delay-ms");
        let blocks = parse("<!-- id: MicDelay -->\n## Mic **delay**\n\n## Next");
        let names = |block: &Block| match block {
            Block::Heading { names, level, .. } => (names.clone(), *level),
            other => panic!("{other:?}"),
        };
        let given = vec!["mic-delay".to_string(), "MicDelay".into()];
        assert_eq!(names(&blocks[0]), (given, 2));
        assert_eq!(names(&blocks[1]), (vec!["next".into()], 2));
    }

    #[test]
    fn lines_belong_to_their_block() {
        let source = "\
# Title
One line
goes on.
- first
  goes on
- second
    - inner

3. three
4. four

> Note
> goes on.
>
> Second.

| Key | Effect |
|---|---|
| `|` | a **bar** |

```sh
  cd x

| no table
```
![A picture](pictures/two.words.jpg)
End

---

*Small [print](a.md).*

**All** is **bold**";
        let blocks = parse(source);
        let kinds: Vec<String> = blocks
            .iter()
            .map(|block| match block {
                Block::Heading { text, .. } => format!("H {}", plain(text)),
                Block::Paragraph(text) => format!("P {}", plain(text)),
                Block::List(items) => items
                    .iter()
                    .map(|i| format!("{:?} {} {};", i.number, i.depth, plain(&i.text)))
                    .collect(),
                Block::Table { head, rows } => {
                    format!("T {} {} {}", head.len(), rows.len(), plain(&rows[0][1]))
                }
                Block::Note(texts) => format!("N {}", texts.len()),
                Block::Code(lines) => format!("C {lines:?}"),
                Block::Small(text) => format!("S {}", plain(text)),
                Block::Picture { name, alt } => format!("I {name} {alt}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "H Title",
                "P One line goes on.",
                "None 0 first goes on;None 0 second;None 1 inner;",
                "Some(3) 0 three;Some(4) 0 four;",
                "N 2",
                "T 2 1 a bar",
                "C [\"  cd x\", \"\", \"| no table\"]",
                "I two A picture",
                "P End",
                "S Small print.",
                "P All is bold",
            ]
        );
    }
}
