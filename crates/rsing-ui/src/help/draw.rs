//! The picture of the help: a bar with the search, the contents on the left,
//! the page on the right and the keys at the bottom.

use rsing_render::*;

use super::layout::{lay, Basis, Goal, Ink, Kind, Piece};
use super::{pages, Help, Target};
use crate::i18n::{language, tr};
use crate::pointer::{Action, HitRegion};
use crate::starlight::{button_content, fit, label};
use crate::viewport_scale;

/// A picture that the caller draws, because it owns the textures.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub name: String,
    pub rect: Rect,
    pub radius: f32,
}

/// Shapes and texts, and the pictures over them.
#[derive(Debug, Default)]
pub struct Layer {
    pub list: DrawList,
    pub pictures: Vec<Placed>,
}

/// Where everything is.
#[derive(Clone, Copy, Debug)]
struct Frame {
    s: f32,
    bar: Rect,
    contents: Rect,
    /// What is seen of the page.
    page: Rect,
    foot: Rect,
}

impl Frame {
    fn new(w: f32, h: f32) -> Self {
        let s = viewport_scale(w, h);
        let (bar, foot, side) = (66.0 * s, 44.0 * s, 300.0 * s);
        let (top, height) = (bar, h - bar - foot);
        // Long lines are hard to read, so a wide window has wide margins.
        let room = w - side - 88.0 * s;
        let width = room.min(860.0 * s);
        let x = side + 44.0 * s + ((room - width) / 2.0).min(60.0 * s);
        Self {
            s,
            bar: Rect::new(0.0, 0.0, w, bar),
            contents: Rect::new(0.0, top, side, height),
            page: Rect::new(x, top, width, height),
            foot: Rect::new(0.0, h - foot, w, foot),
        }
    }
}

/// Whether the pointer is over the contents list.
pub fn over_contents([x, y]: [f32; 2], w: f32, h: f32) -> bool {
    let area = Frame::new(w, h).contents;
    x < area.right() && (area.y..area.bottom()).contains(&y)
}

struct Pen<'a> {
    gpu: &'a Gpu,
    text: &'a mut TextRenderer,
    list: DrawList,
    hits: &'a mut Vec<HitRegion>,
    hovered: Option<Target>,
}

impl Pen<'_> {
    fn write(&mut self, value: &str, x: f32, y: f32, font: FontSpec, ink: Color) -> f32 {
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let list = &mut self.list;
        let size = self
            .text
            .draw(device, queue, list, x, y, value, font, ink, None);
        size.0
    }

    /// One line in the middle of `rect`, shorter if there is no room.
    fn line(&mut self, value: &str, rect: Rect, font: FontSpec, ink: Color) {
        let (value, font) = fit(self.text, value, font, rect.w, 0.75);
        let y = rect.centery() - font.size * 0.625;
        self.write(&value, rect.x, y, font, ink);
    }

    fn hit(&mut self, rect: Rect, radius: f32, target: Target) {
        let region = HitRegion::new(rect, Action::Help(target));
        self.hits.push(region.rounded(radius));
    }

    fn button(&mut self, rect: Rect, caption: &str, icon: &str, target: Target, s: f32) {
        let radius = 10.0 * s;
        let fill = if self.hovered == Some(target) {
            SURFACE
        } else {
            SURFACE_SOFT
        };
        let list = &mut self.list;
        list.rrect(rect.x, rect.y, rect.w, rect.h, radius, fill);
        list.rrect_stroke(rect.x, rect.y, rect.w, rect.h, radius, s, PANEL_BORDER);
        let font = FontSpec::body(16.0 * s);
        let (text, gpu) = (&mut *self.text, self.gpu);
        button_content(text, gpu, list, caption, rect, font, TEXT, Some(icon));
        self.hit(rect, radius, target);
    }
}

/// The button that opens the help, with its key. `right` and `y` are its upper
/// right corner. Returns its width.
#[allow(clippy::too_many_arguments)]
pub fn opener(
    right: f32,
    y: f32,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    s: f32,
    hits: &mut Vec<HitRegion>,
) -> f32 {
    let (h, pad, gap) = (32.0 * s, 12.0 * s, 8.0 * s);
    let (key_font, font) = (FontSpec::body(13.0 * s), FontSpec::body(16.0 * s));
    let key = crate::pad::key("F1").unwrap_or_default();
    let key_w = text.measure(&key, key_font, None).0;
    let caption = tr(if crate::pad::active() {
        "Actions and help"
    } else {
        "Help"
    });
    let caption_w = text.measure(caption, font, None).0.min(160.0 * s);
    let width = pad * 2.0 + key_w + gap + caption_w;
    let r = Rect::new(right - width, y, width, h);
    list.rrect(r.x, r.y, r.w, r.h, h / 2.0, SURFACE_SOFT.with_alpha(0.85));
    list.rrect_stroke(r.x, r.y, r.w, r.h, h / 2.0, s, PANEL_BORDER);
    let mut write = |value: &str, x: f32, font: FontSpec, ink: Color, room: f32| {
        let y = r.centery() - font.size * 0.625;
        label(text, gpu, list, value, x, y, font, ink, room);
    };
    write(&key, r.x + pad, key_font, TEXT_DIM, key_w + 1.0);
    let x = r.x + pad + key_w + gap;
    write(caption, x, font, TEXT, caption_w + 1.0);
    let region = HitRegion::new(r, Action::Help(Target::Open));
    hits.push(region.rounded(h / 2.0));
    width
}

/// Draw everything and publish the controls. `loaded` tells which pictures the
/// caller can draw already; others keep an empty place.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    help: &mut Help,
    hovered: Option<Target>,
    loaded: &dyn Fn(&str) -> bool,
    gpu: &Gpu,
    text: &mut TextRenderer,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> [Layer; 2] {
    let frame = Frame::new(w, h);
    help.lay_out(&frame, text);
    let mut pen = Pen {
        gpu,
        text,
        list: DrawList::new(),
        hits,
        hovered,
    };
    pen.list.rrect(0.0, 0.0, w, h, 0.0, BG);
    let pictures = page(help, &frame, loaded, &mut pen);
    let below = Layer {
        list: std::mem::take(&mut pen.list),
        pictures,
    };
    // Bars lie over the pictures, which have no clip of their own.
    contents(help, &frame, &mut pen);
    // Keep focus visible even on short pages without a scroll bar.
    if help.place.inside && !help.searching() {
        let s = frame.s;
        let left = frame.page.x - 20.0 * s;
        pen.list.rrect_stroke(
            left,
            frame.page.y + 3.0 * s,
            w - left - 4.0 * s,
            frame.page.h - 6.0 * s,
            12.0 * s,
            2.0 * s,
            ACCENT,
        );
    }
    bars(help, &frame, &mut pen);
    let mut pictures = Vec::new();
    if let Some(name) = &help.picture {
        pictures.push(enlarged(name, w, h, frame.s, &mut pen));
    }
    let above = Layer {
        list: pen.list,
        pictures,
    };
    [below, above]
}

impl Help {
    /// Lay the shown page out if that has not happened yet, go to the heading
    /// that was asked for, and keep the scroll inside the page.
    fn lay_out(&mut self, frame: &Frame, text: &mut TextRenderer) {
        let s = frame.s;
        let basis = Basis {
            page: self.shown().page,
            language: language(),
            width: frame.page.w,
            scale: s,
        };
        if self.laid.basis != Some(basis) {
            let blocks = self.blocks(basis.page, basis.language);
            self.laid = lay(&blocks, basis, text);
        }
        self.view = frame.page.h / s;
        // Room above the title and below the last line.
        self.limit = ((self.laid.height + 72.0 * s) / s - self.view).max(0.0);
        let mut scroll = self.shown().scroll;
        if let Some(name) = self.heading.take() {
            let places = self.laid.headings.iter();
            let place = places
                .enumerate()
                .find(|(_, (names, _))| names.contains(&name));
            // The first one stands at the top anyway.
            if let Some((i, (_, y))) = place {
                scroll = if i == 0 { 0.0 } else { y / s };
            }
        }
        let limit = self.limit;
        self.shown_mut().scroll = scroll.clamp(0.0, limit);
    }
}

fn color(ink: Ink) -> Color {
    match ink {
        Ink::Text => TEXT,
        Ink::Dim => TEXT_DIM,
        Ink::Title => TEXT,
        Ink::Link => ACCENT,
    }
}

/// The part of the page that is seen. Returns its pictures.
fn page(help: &Help, frame: &Frame, loaded: &dyn Fn(&str) -> bool, pen: &mut Pen) -> Vec<Placed> {
    let (s, area) = (frame.s, frame.page);
    let top = area.y + 28.0 * s - help.shown().scroll * s;
    let place = |r: Rect| Rect::new(area.x + r.x, (top + r.y).round(), r.w, r.h);
    let seen = |r: &Rect| r.bottom() > area.y && r.y < area.bottom();
    let mut pictures = Vec::new();
    for piece in &help.laid.pieces {
        let r = place(piece.rect);
        if seen(&r) {
            draw_piece(piece, r, s, loaded, &mut pictures, pen);
        }
    }
    for (i, item) in help.laid.items.iter().enumerate() {
        let target = Target::Item(i);
        let marked = help.item == Some(i);
        let picture = matches!(item.goal, Goal::Picture(_));
        for r in item.areas.iter().map(|area| place(*area)).filter(seen) {
            let edge = 3.0 * s;
            if marked {
                let around = Rect::new(r.x - edge, r.y - edge, r.w + 2.0 * edge, r.h + 2.0 * edge);
                let radius = if picture { 13.0 } else { 6.0 } * s;
                pen.list.rrect_stroke(
                    around.x,
                    around.y,
                    around.w,
                    around.h,
                    radius,
                    2.0 * s,
                    ACCENT,
                );
            }
            if !picture {
                let strong = marked || pen.hovered == Some(target);
                let ink = ACCENT.with_alpha(if strong { 1.0 } else { 0.4 });
                let y = r.bottom() - 5.0 * s;
                pen.list.rrect(r.x, y, r.w, 1.5 * s, 0.0, ink);
            }
            // Only what is not covered by the bars can be clicked.
            let (y, bottom) = (r.y.max(area.y), r.bottom().min(area.bottom()));
            pen.hit(Rect::new(r.x, y, r.w, bottom - y), 10.0 * s, target);
        }
    }
    // How far down the page is, and how much of it is seen.
    if let Some([start, length]) = help.thumb() {
        let (x, w) = (frame.foot.right() - 16.0 * s, 8.0 * s);
        let track = Rect::new(x, area.y + 8.0 * s, w, area.h - 16.0 * s);
        pen.list
            .rrect(track.x, track.y, w, track.h, w / 2.0, SURFACE_SOFT);
        let ink = match pen.hovered == Some(Target::Bar) {
            true => TEXT_DIM,
            false if help.place.inside => ACCENT,
            false => TEXT_MUTED,
        };
        let (y, h) = (track.y + start * track.h, length * track.h);
        pen.list.rrect(track.x, y, w, h, w / 2.0, ink);
        // Wider than it looks, so that it is easy to take.
        let around = Rect::new(x - 8.0 * s, track.y, w + 16.0 * s, track.h);
        pen.hit(around, 0.0, Target::Bar);
    }
    pictures
}

fn draw_piece(
    piece: &Piece,
    r: Rect,
    s: f32,
    loaded: &dyn Fn(&str) -> bool,
    pictures: &mut Vec<Placed>,
    pen: &mut Pen,
) {
    let middle = |font: FontSpec| r.centery() - font.size * 0.625;
    match &piece.kind {
        Kind::Text { text, font, ink } => {
            pen.write(text, r.x, middle(*font), *font, color(*ink));
        }
        Kind::Cap { text, font } => {
            let h = font.size * 1.5;
            let y = r.centery() - h / 2.0;
            let list = &mut pen.list;
            list.rrect(r.x, y, r.w, h, 5.0 * s, SURFACE);
            list.rrect_stroke(r.x, y, r.w, h, 5.0 * s, s, TEXT_MUTED);
            pen.write(text, r.x + 7.0 * s, middle(*font), *font, TEXT);
        }
        Kind::Literal { text, font } => {
            let h = font.size * 1.45;
            let y = r.centery() - h / 2.0;
            pen.list.rrect(r.x, y, r.w, h, 4.0 * s, SURFACE_SOFT);
            pen.write(text, r.x + 4.0 * s, middle(*font), *font, TEXT);
        }
        Kind::Number(number) => {
            pen.list.circle(r.x, r.y, r.w, ACCENT);
            let font = FontSpec::body(14.0 * s);
            let number = number.to_string();
            let width = pen.text.measure(&number, font, None).0;
            pen.write(
                &number,
                r.centerx() - width / 2.0,
                middle(font),
                font,
                SCRIM,
            );
        }
        Kind::Dot => pen.list.circle(r.x, r.y, r.w, ACCENT),
        Kind::Note => {
            pen.list.rrect(r.x, r.y, r.w, r.h, 10.0 * s, SURFACE_SOFT);
            let bar = r.h - 16.0 * s;
            pen.list
                .rrect(r.x + 6.0 * s, r.y + 8.0 * s, 4.0 * s, bar, 2.0 * s, ACCENT);
        }
        Kind::Code => pen.list.rrect(r.x, r.y, r.w, r.h, 8.0 * s, SURFACE_SOFT),
        Kind::Rule => pen.list.rrect(r.x, r.y, r.w, r.h, 0.0, PANEL_BORDER),
        Kind::Picture(name) => {
            let radius = 10.0 * s;
            pen.list.rrect(r.x, r.y, r.w, r.h, radius, SURFACE_SOFT);
            if loaded(name) {
                pictures.push(Placed {
                    name: name.clone(),
                    rect: r,
                    radius,
                });
            }
        }
    }
}

/// The pages, or what the search has found.
fn contents(help: &mut Help, frame: &Frame, pen: &mut Pen) {
    let (s, area) = (frame.s, frame.contents);
    pen.list.rrect(area.x, area.y, area.w, area.h, 0.0, SURFACE);
    let start = pen.list.items.len();
    let first_hit = pen.hits.len();
    let (row_h, title_h) = (28.0 * s, 32.0 * s);
    let inside = |r: &Rect| r.bottom() > area.y && r.y < area.bottom();
    let mut y = area.y + 8.0 * s - help.contents.scroll * s;
    let begin = y;
    let mut current = None;
    let language = language();
    // Without the focus the current row has only a bar, as in the settings.
    let inside_page = help.place.inside && !help.searching();
    let row = |pen: &mut Pen, r: Rect, target: Target, chosen: bool| -> Color {
        let ground = match (chosen, pen.hovered == Some(target)) {
            (true, _) if !inside_page => Some(ACCENT),
            (true, _) | (_, true) => Some(SURFACE_SOFT),
            _ => None,
        };
        if let Some(ground) = ground {
            pen.list.rrect(r.x, r.y, r.w, r.h, 8.0 * s, ground);
        }
        if chosen && inside_page {
            let (y, h) = (r.y + r.h * 0.2, r.h * 0.6);
            pen.list.rrect(r.x, y, 4.0 * s, h, 2.0 * s, ACCENT);
        }
        pen.hit(r, 8.0 * s, target);
        if chosen && !inside_page {
            SCRIM
        } else {
            TEXT
        }
    };
    let (x, w) = (area.x + 14.0 * s, area.w - 28.0 * s);
    if help.searching() {
        if help.found.is_empty() {
            let r = Rect::new(x + 10.0 * s, y, w - 20.0 * s, title_h);
            pen.line(tr("No matches"), r, FontSpec::body(17.0 * s), TEXT_DIM);
        }
        for found in 0..help.found.len() {
            let r = Rect::new(x, y, w, 46.0 * s);
            let chosen = found == help.chosen;
            if chosen {
                current = Some((r.y, r.bottom()));
            }
            y = r.bottom() + 2.0 * s;
            let Some(section) = help.section(found).filter(|_| inside(&r)) else {
                continue;
            };
            let ink = row(pen, r, Target::Found(found), chosen);
            let line = Rect::new(r.x + 10.0 * s, r.y + 3.0 * s, r.w - 20.0 * s, 22.0 * s);
            pen.line(&section.heading, line, FontSpec::body(16.0 * s), ink);
            let below = Rect::new(line.x, line.bottom() - 2.0 * s, line.w, 19.0 * s);
            let title = pages::at(section.page).title(language);
            let ink = if chosen { SCRIM } else { TEXT_DIM };
            pen.line(&title, below, FontSpec::body(13.0 * s), ink);
        }
    } else {
        let mut index = 0;
        for group in pages::GROUPS {
            let r = Rect::new(x + 10.0 * s, y, w - 20.0 * s, title_h);
            if inside(&r) {
                let font = FontSpec::body(13.0 * s);
                pen.line(group.title(language), r, font, TEXT_DIM);
            }
            y = r.bottom();
            for page in group.pages {
                let r = Rect::new(x, y, w, row_h);
                let chosen = index == help.place.page;
                if chosen {
                    current = Some((r.y, r.bottom()));
                }
                if inside(&r) {
                    let ink = row(pen, r, Target::Page(index), chosen);
                    let line = Rect::new(r.x + 10.0 * s, r.y, r.w - 20.0 * s, r.h);
                    pen.line(&page.title(language), line, FontSpec::body(16.0 * s), ink);
                }
                y = r.bottom();
                index += 1;
            }
        }
    }
    pen.list.clip_since(start, area);
    for hit in &mut pen.hits[first_hit..] {
        let (top, bottom) = (hit.rect.y.max(area.y), hit.rect.bottom().min(area.bottom()));
        (hit.rect.y, hit.rect.h) = (top, (bottom - top).max(0.0));
    }
    let list = &mut help.contents;
    list.limit = ((y - begin + 16.0 * s - area.h) / s).max(0.0);
    if std::mem::take(&mut list.reveal) {
        // Seen from the next frame on.
        if let Some((top, bottom)) = current {
            let margin = 24.0 * s;
            if top < area.y + margin {
                list.scroll -= (area.y + margin - top) / s;
            } else if bottom > area.bottom() - margin {
                list.scroll += (bottom - area.bottom() + margin) / s;
            }
        }
    }
    list.scroll = list.scroll.clamp(0.0, list.limit);
}

fn bars(help: &Help, frame: &Frame, pen: &mut Pen) {
    let s = frame.s;
    for r in [frame.bar, frame.foot] {
        pen.list.rrect(r.x, r.y, r.w, r.h, 0.0, SURFACE);
    }
    let thin = s.max(1.0);
    for y in [frame.bar.bottom() - thin, frame.foot.y] {
        pen.list.rrect(0.0, y, frame.bar.w, thin, 0.0, PANEL_BORDER);
    }
    let bar = frame.bar;
    let control = |x: f32, w: f32| Rect::new(x, bar.y + 15.0 * s, w, 36.0 * s);
    pen.button(
        control(14.0 * s, 110.0 * s),
        tr("Back"),
        "arrow_left",
        Target::Back,
        s,
    );
    let title = control(144.0 * s, frame.contents.w - 158.0 * s);
    pen.line(tr("Help"), title, FontSpec::heading(26.0 * s), TEXT);
    let close = control(bar.w - 144.0 * s, 130.0 * s);
    pen.button(close, tr("Close"), "cross", Target::Close, s);
    // The search. Keys go there from everywhere, so it needs no click.
    let field = control(frame.contents.right() + 14.0 * s, 0.0);
    let width = (close.x - field.x - 14.0 * s).min(460.0 * s);
    let field = Rect::new(field.x, field.y, width, field.h);
    let radius = field.h / 2.0;
    pen.list
        .rrect(field.x, field.y, field.w, field.h, radius, SURFACE_SOFT);
    let edge = if help.searching() {
        ACCENT
    } else {
        PANEL_BORDER
    };
    pen.list
        .rrect_stroke(field.x, field.y, field.w, field.h, radius, s, edge);
    let d = 17.0 * s;
    let icon = Rect::new(field.x + 14.0 * s, field.centery() - d / 2.0, d, d);
    draw_icon(&mut pen.list, "search", icon, TEXT_DIM);
    let x = icon.right() + 10.0 * s;
    let line = Rect::new(x, field.y, field.right() - x - 16.0 * s, field.h);
    let font = FontSpec::body(17.0 * s);
    if help.searching() {
        // The end of a long query is what somebody types.
        let mut shown = help.query.as_str();
        while pen.text.measure(shown, font, None).0 > line.w {
            let mut rest = shown.chars();
            rest.next();
            shown = rest.as_str();
        }
        pen.line(shown, line, font, TEXT);
        let end = line.x + pen.text.measure(shown, font, None).0 + 2.0 * s;
        let caret = 20.0 * s;
        pen.list.rrect(
            end,
            field.centery() - caret / 2.0,
            2.0 * s,
            caret,
            0.0,
            ACCENT,
        );
    } else {
        let search = crate::pad::sign(rsing_render::PadSign::Stick)
            .map(|stick| format!("{stick} {}", tr("Search")));
        pen.line(
            search.as_deref().unwrap_or_else(|| tr("Type to search")),
            line,
            font,
            TEXT_DIM,
        );
    }
    let hint = crate::pad::hint_with(
        if help.picture.is_some() {
            "Esc = back"
        } else if help.searching() {
            "Up/Down = choose   Enter = open   Esc = back"
        } else if help.place.inside {
            "Up/Down = scroll   Left = pages   Tab = link   Esc = back   F1 = close"
        } else {
            "Up/Down = page   Right = read   Tab = link   Esc = back   F1 = close"
        },
        &[
            ("Tab", &[rsing_render::PadSign::RightShoulder]),
            ("Left", &[rsing_render::PadSign::Horizontal]),
            ("Right", &[rsing_render::PadSign::Horizontal]),
        ],
    );
    let hint = if help.picture.is_none() && crate::pad::active() {
        use rsing_render::PadSign::{North, West};
        format!("{hint}   {}", crate::pad::bounds_hint(West, North)).into()
    } else {
        hint
    };
    let foot = frame.foot;
    let line = Rect::new(20.0 * s, foot.y, foot.w - 40.0 * s, foot.h);
    pen.line(&hint, line, FontSpec::body(16.0 * s), TEXT_DIM);
}

/// A picture as large as the window allows, over everything else.
fn enlarged(name: &str, w: f32, h: f32, s: f32, pen: &mut Pen) -> Placed {
    pen.list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(0.92));
    let (pw, ph) = pages::picture_size(name, language()).unwrap_or((16.0, 9.0));
    let factor = ((w - 32.0 * s) / pw).min((h - 32.0 * s) / ph);
    let (width, height) = ((pw * factor).round(), (ph * factor).round());
    let rect = Rect::new(
        ((w - width) / 2.0).round(),
        ((h - height) / 2.0).round(),
        width,
        height,
    );
    // A click anywhere closes it, not what lies below.
    pen.hits.clear();
    pen.hit(Rect::new(0.0, 0.0, w, h), 0.0, Target::Picture);
    Placed {
        name: name.into(),
        rect,
        radius: 8.0 * s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_of_the_help_shows_the_key_or_the_button() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut width = |look| {
            crate::pad::set_look(look);
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            let width = opener(900.0, 0.0, &gpu, &mut text, &mut list, 1.0, &mut hits);
            crate::pad::set_look(None);
            width
        };
        let keys = width(None);
        assert_ne!(width(Some(crate::pad::Look::default())), keys);
        assert_eq!(width(None), keys);
    }
}
