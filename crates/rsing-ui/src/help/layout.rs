//! Where everything of a page is. It is measured once for a page, a language
//! and a width; drawing only picks what is seen.

use rsing_library::Language;
use rsing_render::{FontSpec, Rect, TextRenderer, Weight};

use super::keys::is_key;
use super::markdown::{Block, Item, Span, Style};
use super::pages;

/// What a color stands for; themes differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Text,
    Dim,
    Title,
    Link,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    Text {
        text: String,
        font: FontSpec,
        ink: Ink,
    },
    /// Keys in a frame.
    Cap {
        text: String,
        font: FontSpec,
    },
    /// Something typed literally, on a darker ground.
    Literal {
        text: String,
        font: FontSpec,
    },
    /// The number of an item, as it stands in a picture.
    Number(usize),
    Dot,
    Note,
    Code,
    Rule,
    Picture(String),
}

/// One thing at its place on the page, in pixels from its upper left corner.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Piece {
    pub rect: Rect,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Goal {
    Link(String),
    Picture(String),
}

/// A link or a picture. A link has an area for each of its lines.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Reach {
    pub areas: Vec<Rect>,
    pub goal: Goal,
}

impl Reach {
    pub fn top(&self) -> f32 {
        self.areas.first().map_or(0.0, |area| area.y)
    }

    pub fn bottom(&self) -> f32 {
        self.areas.last().map_or(0.0, |area| area.bottom())
    }
}

/// What a layout depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Basis {
    pub page: usize,
    pub language: Language,
    pub width: f32,
    pub scale: f32,
}

#[derive(Debug, Default)]
pub(super) struct Laid {
    pub basis: Option<Basis>,
    pub scale: f32,
    pub pieces: Vec<Piece>,
    pub items: Vec<Reach>,
    /// Names of the headings and how far down they are.
    pub headings: Vec<(Vec<String>, f32)>,
    pub height: f32,
}

const BODY: f32 = 18.0;
const LINE: f32 = 1.5;

/// A word, or keys, with what follows it.
struct Token {
    text: String,
    style: Style,
    /// Index of the link among the items.
    link: Option<usize>,
    width: f32,
    /// A space is before it, or a line may begin here without one.
    space: bool,
    breaks: bool,
}

/// How a text is set.
#[derive(Clone, Copy)]
struct Setting {
    size: f32,
    weight: Weight,
    heading: bool,
    ink: Ink,
}

struct Flow<'a> {
    text: &'a mut TextRenderer,
    language: Language,
    s: f32,
    out: Laid,
}

pub(super) fn lay(blocks: &[Block], basis: Basis, text: &mut TextRenderer) -> Laid {
    let mut flow = Flow {
        text,
        language: basis.language,
        s: basis.scale,
        out: Laid {
            basis: Some(basis),
            scale: basis.scale,
            ..Default::default()
        },
    };
    let mut y = 0.0;
    let mut before = None;
    for block in blocks {
        y += flow.gap(before, block);
        y = flow.block(block, y, basis.width);
        before = Some(block);
    }
    flow.out.height = y;
    flow.out
}

/// Chinese and Japanese lines may end behind every sign.
fn ideographic(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}')
}

/// Signs that never begin a line.
fn closes(c: char) -> bool {
    matches!(
        c,
        '、' | '。' | '，' | '．' | '！' | '？' | '：' | '；' | '）' | '」' | '』' | 'ー' | '々'
    )
}

/// Words, each with whether a space is before it and whether a line may begin
/// with it.
fn words(text: &str) -> Vec<(String, bool, bool)> {
    let mut words: Vec<(String, bool, bool)> = Vec::new();
    let mut space = false;
    let mut last = None;
    for c in text.chars() {
        // A space that does not break stays inside its word.
        if c == ' ' {
            space = true;
            continue;
        }
        let breaks = last.is_some_and(|l| ideographic(l) || ideographic(c)) && !closes(c);
        match words.last_mut() {
            Some((word, ..)) if !space && !breaks => word.push(c),
            _ => words.push((c.into(), space, space || breaks)),
        }
        (space, last) = (false, Some(c));
    }
    if space {
        // The next piece of the text begins behind it.
        words.push((String::new(), true, true));
    }
    words
}

impl Flow<'_> {
    fn gap(&self, before: Option<&Block>, block: &Block) -> f32 {
        let points = match (before, block) {
            (None, _) => 0.0,
            (_, Block::Heading { level: 2, .. }) => 30.0,
            (_, Block::Heading { .. }) => 22.0,
            (_, Block::Small(_)) => 34.0,
            (Some(Block::Heading { .. }), _) => 8.0,
            (Some(Block::Picture { .. }), _) | (_, Block::Picture { .. }) => 16.0,
            _ => 13.0,
        };
        points * self.s
    }

    fn body(&self) -> Setting {
        Setting {
            size: BODY * self.s,
            weight: Weight::Regular,
            heading: false,
            ink: Ink::Text,
        }
    }

    fn block(&mut self, block: &Block, y: f32, w: f32) -> f32 {
        let s = self.s;
        let body = self.body();
        match block {
            Block::Heading { level, text, names } => {
                self.out.headings.push((names.clone(), y));
                let setting = Setting {
                    size: [34.0, 25.0, 20.0][(level - 1).min(2)] * s,
                    weight: Weight::SemiBold,
                    heading: true,
                    ink: Ink::Title,
                };
                self.text(text, setting, 0.0, y, w)
            }
            Block::Paragraph(text) => self.text(text, body, 0.0, y, w),
            Block::Small(text) => {
                let small = Setting {
                    size: 14.0 * s,
                    ink: Ink::Dim,
                    ..body
                };
                self.text(text, small, 0.0, y, w)
            }
            Block::List(items) => self.list(items, y, w),
            Block::Table { head, rows } => self.table(head, rows, y, w),
            Block::Note(texts) => {
                let at = self.out.pieces.len();
                let (pad, gap) = (14.0 * s, 8.0 * s);
                let mut below = y + pad - gap;
                for text in texts {
                    below = self.text(text, body, 20.0 * s, below + gap, w - 36.0 * s);
                }
                let rect = Rect::new(0.0, y, w, below + pad - y);
                self.insert(at, rect, Kind::Note);
                rect.bottom()
            }
            Block::Code(lines) => {
                let font = FontSpec::body(16.0 * s);
                let (pad, line_h) = (12.0 * s, 24.0 * s);
                let rect = Rect::new(0.0, y, w, lines.len() as f32 * line_h + 2.0 * pad);
                self.put(rect, Kind::Code);
                for (i, line) in lines.iter().enumerate() {
                    let y = y + pad + i as f32 * line_h;
                    let (text, ink) = (line.clone(), Ink::Text);
                    let rect = Rect::new(pad, y, w - 2.0 * pad, line_h);
                    self.put(rect, Kind::Text { text, font, ink });
                }
                rect.bottom()
            }
            Block::Picture { name, .. } => {
                let (pw, ph) = pages::picture_size(name, self.language).unwrap_or((16.0, 9.0));
                let width = w.min(720.0 * s);
                let rect = Rect::new(0.0, y, width, (width * ph / pw).round());
                self.put(rect, Kind::Picture(name.clone()));
                self.out.items.push(Reach {
                    areas: vec![rect],
                    goal: Goal::Picture(name.clone()),
                });
                rect.bottom()
            }
        }
    }

    fn list(&mut self, items: &[Item], mut y: f32, w: f32) -> f32 {
        let s = self.s;
        let line = BODY * LINE * s;
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                y += 5.0 * s;
            }
            let x = 26.0 * s * item.depth as f32;
            let indent = match item.number {
                Some(number) => {
                    let d = 24.0 * s;
                    let rect = Rect::new(x, y + (line - d) / 2.0, d, d);
                    self.put(rect, Kind::Number(number));
                    34.0 * s
                }
                None => {
                    let d = 6.0 * s;
                    let rect = Rect::new(x + 6.0 * s, y + (line - d) / 2.0, d, d);
                    self.put(rect, Kind::Dot);
                    22.0 * s
                }
            };
            y = self.text(&item.text, self.body(), x + indent, y, w - x - indent);
        }
        y
    }

    fn table(&mut self, head: &[Vec<Span>], rows: &[Vec<Vec<Span>>], mut y: f32, w: f32) -> f32 {
        let s = self.s;
        let gap = 22.0 * s;
        let body = self.body();
        let titles = Setting {
            size: 16.0 * s,
            weight: Weight::SemiBold,
            ink: Ink::Dim,
            ..body
        };
        let room = w - gap * head.len().saturating_sub(1) as f32;
        let fixed = binding_columns(head, self.language, w, gap);
        let bindings = fixed.is_some();
        let widths = fixed.unwrap_or_else(|| self.article_columns(head, rows, titles, room));
        let titled = head.iter().any(|cell| !cell.is_empty());
        let head = titled.then_some((head, titles));
        for (cells, setting) in head
            .into_iter()
            .chain(rows.iter().map(|row| (row.as_slice(), body)))
        {
            let mut x = 0.0;
            let mut below = y;
            for (cell, width) in cells.iter().zip(&widths) {
                let style = if bindings {
                    self.binding_style(cell, setting, *width)
                } else {
                    setting
                };
                below = below.max(self.text(cell, style, x, y + 5.0 * s, *width));
                x += width + gap;
            }
            y = below + 5.0 * s;
            let across = (widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32).min(w);
            self.put(Rect::new(0.0, y, across, s.max(1.0)), Kind::Rule);
            y += s.max(1.0);
        }
        y
    }

    fn article_columns(
        &mut self,
        head: &[Vec<Span>],
        rows: &[Vec<Vec<Span>>],
        titles: Setting,
        room: f32,
    ) -> Vec<f32> {
        let body = self.body();
        // Width of every column in one line, and of its longest word.
        let mut wide = vec![0.0_f32; head.len()];
        let mut least = wide.clone();
        let set = std::iter::once((head, titles));
        for (cells, setting) in set.chain(rows.iter().map(|row| (row.as_slice(), body))) {
            for (column, cell) in cells.iter().enumerate().take(head.len()) {
                let tokens = self.tokens(cell, setting, &[]);
                let space = self.space(setting);
                let sum = |tokens: &[Token]| -> f32 {
                    let gaps = tokens.iter().skip(1).filter(|t| t.space).count();
                    tokens.iter().map(|t| t.width).sum::<f32>() + gaps as f32 * space
                };
                wide[column] = wide[column].max(sum(&tokens));
                for chunk in chunks(&tokens) {
                    least[column] = least[column].max(sum(&tokens[chunk]));
                }
            }
        }
        share(&wide, &least, room)
    }

    /// Wrap between shortcuts first. Only a single unbreakable chord, group
    /// of controller signs or long word can require a smaller font.
    fn binding_style(&mut self, cell: &[Span], mut setting: Setting, width: f32) -> Setting {
        for _ in 0..3 {
            let tokens = self.tokens(cell, setting, &[]);
            let widest = chunks(&tokens)
                .into_iter()
                .map(|range| tokens[range].iter().map(|token| token.width).sum::<f32>())
                .fold(0.0, f32::max);
            if widest <= width + 0.5 {
                break;
            }
            setting.size *= (width / widest * 0.96).clamp(0.1, 0.97);
        }
        setting
    }

    fn put(&mut self, rect: Rect, kind: Kind) {
        self.out.pieces.push(Piece { rect, kind });
    }

    /// Below what is drawn already since `at`.
    fn insert(&mut self, at: usize, rect: Rect, kind: Kind) {
        self.out.pieces.insert(at, Piece { rect, kind });
    }

    fn font(&self, style: Style, setting: Setting) -> FontSpec {
        let base = match setting.heading {
            true => FontSpec::heading(setting.size),
            false => FontSpec::body(setting.size),
        };
        match style {
            Style::Plain => FontSpec {
                weight: setting.weight,
                ..base
            },
            Style::Bold => FontSpec {
                weight: Weight::SemiBold,
                ..base
            },
            Style::Code => FontSpec {
                size: (setting.size * 0.88).round(),
                ..FontSpec::body(setting.size)
            },
        }
    }

    fn space(&mut self, setting: Setting) -> f32 {
        let font = self.font(Style::Plain, setting);
        let mut width = |text| self.text.measure(text, font, None).0;
        width("n n") - width("nn")
    }

    /// Cut a text into what cannot be divided. `links` are the items of the
    /// links in it, one for each span that has one.
    fn tokens(&mut self, spans: &[Span], setting: Setting, links: &[usize]) -> Vec<Token> {
        let mut tokens: Vec<Token> = Vec::new();
        let mut links = links.iter();
        let mut space = false;
        for span in spans {
            let link = span.link.as_ref().and_then(|_| links.next().copied());
            let font = self.font(span.style, setting);
            let words = match span.style {
                Style::Code if is_key(&span.text) => vec![(span.text.clone(), false, false)],
                _ => words(&span.text),
            };
            for (text, before, breaks) in words {
                let space_before = before || std::mem::take(&mut space);
                if text.is_empty() {
                    space = true;
                    continue;
                }
                let mut width = self.text.measure(&text, font, None).0;
                if span.style == Style::Code {
                    width += 2.0 * self.padding(&span.text);
                }
                tokens.push(Token {
                    text,
                    style: span.style,
                    link,
                    width,
                    space: space_before,
                    breaks: breaks || space_before,
                });
            }
        }
        tokens
    }

    /// Room left and right of a piece of code.
    fn padding(&self, code: &str) -> f32 {
        if is_key(code) {
            7.0 * self.s
        } else {
            4.0 * self.s
        }
    }

    /// Set a text and return where it ends.
    fn text(&mut self, spans: &[Span], setting: Setting, x: f32, y: f32, w: f32) -> f32 {
        // Neighboring spans with the same goal are one link.
        let mut links = Vec::new();
        let mut last: Option<&str> = None;
        for span in spans {
            if let Some(link) = &span.link {
                if last != Some(link) {
                    self.out.items.push(Reach {
                        areas: Vec::new(),
                        goal: Goal::Link(link.clone()),
                    });
                }
                links.push(self.out.items.len() - 1);
            }
            last = span.link.as_deref();
        }
        let tokens = self.tokens(spans, setting, &links);
        let line_h = (setting.size * if setting.heading { 1.25 } else { LINE }).round();
        let space = self.space(setting);
        let (mut at, mut top) = (x, y);
        // The last piece of the line, if a word can go on in it.
        let mut open: Option<(usize, Style, Option<usize>)> = None;
        for chunk in chunks(&tokens) {
            let chunk = &tokens[chunk];
            let width: f32 = chunk.iter().map(|token| token.width).sum();
            let gap = if chunk[0].space && at > x { space } else { 0.0 };
            if at > x && at + gap + width > x + w + 0.5 {
                (at, top, open) = (x, top + line_h, None);
            }
            for (i, token) in chunk.iter().enumerate() {
                let gap = if i == 0 && token.space && at > x {
                    space
                } else {
                    0.0
                };
                let from = at + gap;
                at = from + token.width;
                let same = (token.style, token.link);
                let joined = open.filter(|_| token.style != Style::Code);
                match joined.filter(|(_, style, link)| (*style, *link) == same) {
                    Some((piece, ..)) => {
                        let piece = &mut self.out.pieces[piece];
                        piece.rect.w = at - piece.rect.x;
                        if let Kind::Text { text, .. } = &mut piece.kind {
                            if gap > 0.0 {
                                text.push(' ');
                            }
                            text.push_str(&token.text);
                        }
                        if let Some(link) = token.link {
                            let area = self.out.items[link].areas.last_mut();
                            area.expect("the link has begun").w = piece.rect.w;
                        }
                    }
                    None => {
                        let rect = Rect::new(from, top, token.width, line_h);
                        if let Some(link) = token.link {
                            self.out.items[link].areas.push(rect);
                        }
                        let font = self.font(token.style, setting);
                        let text = token.text.clone();
                        let kind = match token.style {
                            Style::Code if is_key(&text) => Kind::Cap { text, font },
                            Style::Code => Kind::Literal { text, font },
                            _ => {
                                let ink = match token.link {
                                    Some(_) => Ink::Link,
                                    None => setting.ink,
                                };
                                Kind::Text { text, font, ink }
                            }
                        };
                        self.put(rect, kind);
                        open = Some((self.out.pieces.len() - 1, token.style, token.link));
                    }
                }
            }
        }
        top + line_h
    }
}

/// Tokens between which no line ends, such as keys and the comma behind them.
fn chunks(tokens: &[Token]) -> Vec<std::ops::Range<usize>> {
    let mut chunks: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        match chunks.last_mut() {
            Some(chunk) if !token.breaks => chunk.end = i + 1,
            _ => chunks.push(i..i + 1),
        }
    }
    chunks
}

/// Binding tables use the same grid at a given window size. The screen
/// guide, the key reference and the controller article use different orders.
/// The reference is localized even when the article falls back to English.
fn binding_columns(
    head: &[Vec<Span>],
    language: Language,
    width: f32,
    gap: f32,
) -> Option<Vec<f32>> {
    use super::markdown::plain;
    use crate::i18n::translate;
    let key = |cell: &[Span]| {
        let label = plain(cell);
        [language, pages::written(language)]
            .into_iter()
            .any(|lang| label == translate(lang, "Key"))
    };
    let room = (width - 2.0 * gap).max(0.0);
    let keys = room * 0.32;
    let pad = room * 0.26;
    match head {
        [_, middle, _] if key(middle) => Some(vec![room - keys - pad, keys, pad]),
        [first, _] if key(first) => Some(vec![keys, room + gap - keys]),
        [a, b, _] if plain(a) == "Xbox" && plain(b) == "PlayStation" => {
            Some(vec![pad, pad, room - 2.0 * pad])
        }
        _ => None,
    }
}

/// Widths of columns that want `wide` and need `least`.
fn share(wide: &[f32], least: &[f32], room: f32) -> Vec<f32> {
    let sum = |widths: &[f32]| widths.iter().sum::<f32>();
    // Measured sums and pixels differ by fractions.
    let slack = 1.0;
    if sum(wide) + slack * wide.len() as f32 <= room {
        return wide.iter().map(|w| w + slack).collect();
    }
    let missing: Vec<f32> = wide.iter().zip(least).map(|(w, l)| w - l).collect();
    let part = ((room - sum(least)) / sum(&missing).max(1.0)).clamp(0.0, 1.0);
    let widths = least.iter().zip(&missing);
    widths
        .map(|(least, missing)| least + missing * part)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::markdown::parse;
    use super::*;

    fn laid(source: &str, width: f32) -> Laid {
        let basis = Basis {
            page: 0,
            language: Language::English,
            width,
            scale: 1.0,
        };
        lay(&parse(source), basis, &mut TextRenderer::embedded_only())
    }

    fn texts(laid: &Laid) -> Vec<&str> {
        let pieces = laid.pieces.iter();
        pieces
            .filter_map(|piece| match &piece.kind {
                Kind::Text { text, .. } | Kind::Cap { text, .. } | Kind::Literal { text, .. } => {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn words_wrap_and_stay_with_their_comma() {
        let page = laid("One **two** three, press `Ctrl+E`, then `a.txt`.", 4000.0);
        let expected = [
            "One",
            "two",
            "three, press",
            "Ctrl+E",
            ", then",
            "a.txt",
            ".",
        ];
        assert_eq!(texts(&page), expected);
        assert!(page.pieces.iter().all(|p| p.rect.y == 0.0));
        for pair in page.pieces.windows(2) {
            assert!(pair[1].rect.x >= pair[0].rect.right() - 0.01);
        }
        for width in [40.0, 90.0, 160.0] {
            let page = laid("One **two** three, press `Ctrl+E`, then `a.txt`.", width);
            assert!(page.height > 27.0);
            // A line never begins with a comma.
            for piece in page.pieces.iter().filter(|p| p.rect.x == 0.0) {
                let Kind::Text { text, .. } = &piece.kind else {
                    continue;
                };
                assert!(!text.starts_with([',', '.']), "{text}");
            }
            for piece in page.pieces.iter().filter(|p| p.rect.x > 0.0) {
                assert!(piece.rect.right() <= width + 60.0);
            }
        }
    }

    #[test]
    fn chinese_lines_end_without_spaces() {
        let page = laid(
            "选择歌曲，然后按下键盘上的按键。选择歌曲，然后按下键盘上的按键。",
            120.0,
        );
        assert!(page.pieces.len() > 2);
        for piece in &page.pieces {
            assert!(piece.rect.right() <= 121.0);
        }
        assert!(texts(&page).iter().all(|t| !t.starts_with(['，', '。'])));
    }

    #[test]
    fn a_link_on_two_lines_is_one_item() {
        let page = laid("See [a very long **link** text](songs.md) here", 90.0);
        assert_eq!(page.items.len(), 1);
        let item = &page.items[0];
        assert_eq!(item.goal, Goal::Link("songs.md".into()));
        assert!(item.areas.len() >= 2);
        assert!(item.top() < item.bottom());
        let two = laid("[a](x.md) [b](y.md)", 900.0);
        assert_eq!(two.items.len(), 2);
    }

    #[test]
    fn shortcut_columns_stay_put_when_the_screen_and_controller_change() {
        for width in [572.0, 860.0] {
            let table = |header: &str, body: &str| {
                let page = laid(&format!("| {header} |\n|---|---|---|\n| {body} |"), width);
                let mut columns = Vec::new();
                for piece in page.pieces {
                    assert!(piece.rect.right() <= width + 1.0, "{piece:?}");
                    if piece.kind == Kind::Rule {
                        assert!((piece.rect.w - width).abs() < 0.5);
                        continue;
                    }
                    if piece.rect.y <= 5.0 {
                        columns.push(piece.rect.x);
                    }
                }
                columns
            };
            let menu = table("Effect | Key | Xbox", "Back | `Esc` | B");
            let songs = table("Effect | Key | Xbox / PlayStation", "Search by title, lyrics or artist | `Shift+PageDown` `Shift+PageUp` | View / Share");
            assert_eq!(menu.len(), 3);
            assert_eq!(menu, songs);
            assert_eq!(
                table("Key | Effect", "`F1` | Help"),
                table(
                    "Key | Effect",
                    "`Ctrl+Shift+PageDown` | Page through the queue"
                )
            );
            assert_eq!(
                table("Xbox | PlayStation | Effect", "A | Cross | Select"),
                table(
                    "Xbox | PlayStation | Effect",
                    "Right shoulder | R1 | Next player"
                )
            );
        }
    }

    #[test]
    fn columns_share_the_width() {
        assert_eq!(share(&[10.0, 20.0], &[5.0, 5.0], 100.0), [11.0, 21.0]);
        let narrow = share(&[10.0, 300.0], &[10.0, 40.0], 100.0);
        assert_eq!(narrow, [10.0, 90.0]);
        // Too narrow for everything: words keep their width.
        assert_eq!(share(&[50.0, 60.0], &[30.0, 40.0], 20.0), [30.0, 40.0]);
        let page = laid(
            "| Key | Effect |\n|---|---|\n| `F1` | a long text that needs lines |",
            160.0,
        );
        assert!(page.pieces.iter().all(|p| p.rect.right() <= 161.0));
    }

    #[test]
    fn numbers_and_notes_have_their_place() {
        let page = laid("## One\n\n1. first\n2. second\n\n> note", 500.0);
        let numbers: Vec<_> = page
            .pieces
            .iter()
            .filter_map(|p| match p.kind {
                Kind::Number(n) => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(numbers, [1, 2]);
        assert_eq!(page.headings[0].0, ["one"]);
        let note = page.pieces.iter().position(|p| p.kind == Kind::Note);
        assert_eq!(note, Some(page.pieces.len() - 2), "below its text");
        assert_eq!(page.height, page.pieces[note.unwrap()].rect.bottom());
    }
}
