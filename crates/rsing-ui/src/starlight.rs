//! Shared Starlight visual language. GPU shapes, embedded fonts, runtime tokens.

use crate::i18n::tr;
use crate::viewport_scale;
use rsing_render::*;

/// Shrink a single line down to `floor` of its size, then shorten it. Laying
/// text out is expensive, so both take as few attempts as possible.
pub fn fit(
    text: &mut TextRenderer,
    content: &str,
    mut font: FontSpec,
    max_w: f32,
    floor: f32,
) -> (String, FontSpec) {
    let width = text.measure(content, font, None).0;
    if width <= max_w {
        return (content.to_string(), font);
    }
    let floor = font.size * floor;
    font.size = (font.size * max_w / width).floor().max(floor);
    while text.measure(content, font, None).0 > max_w && font.size > floor {
        font.size = (font.size - 1.0).max(floor);
    }
    if text.measure(content, font, None).0 <= max_w || content.chars().count() < 2 {
        return (content.to_string(), font);
    }
    let shortened = |chars: usize| {
        let kept: String = content.chars().take(chars).collect();
        format!("{}…", kept.trim_end())
    };
    // At least the first character stays, whatever the room.
    let (mut fits, mut too_long) = (1, content.chars().count());
    while too_long - fits > 1 {
        let middle = (fits + too_long) / 2;
        if text.measure(&shortened(middle), font, None).0 <= max_w {
            fits = middle;
        } else {
            too_long = middle;
        }
    }
    (shortened(fits), font)
}

/// A text that fits into its place, with its font and its width.
pub(crate) type Fitted = (String, FontSpec, f32);

pub(crate) fn fit_width(
    text: &mut TextRenderer,
    content: &str,
    font: FontSpec,
    max_w: f32,
    floor: f32,
) -> Fitted {
    let (content, font) = fit(text, content, font, max_w, floor);
    let width = text.measure(&content, font, None).0;
    (content, font, width)
}

/// How far the letters of a part may shrink: a long name loses its end before it
/// gets tiny, but the number in "Part 1" has to stay.
pub fn part_name_floor(part: &str) -> f32 {
    if part.chars().count() > 12 {
        0.85
    } else {
        0.65
    }
}

/// Fit the name of a singer and the part they sing into one row of `room`. The
/// name matters more: it keeps three fifths, and nothing beside it has larger
/// letters.
pub(crate) fn name_and_part(
    text: &mut TextRenderer,
    [(name, name_font), (part, mut part_font)]: [(&str, FontSpec); 2],
    room: f32,
    gap: f32,
) -> [Fitted; 2] {
    let free = room - gap;
    let part_room = (free - text.measure(name, name_font, None).0).max(free * 0.4);
    let floor = part_name_floor(part);
    let mut row = || {
        let beside = fit_width(text, part, part_font, part_room, floor);
        let own = fit_width(text, name, name_font, free - beside.2, 0.65);
        part_font.size = part_font.size.min(own.1.size);
        [own, beside]
    };
    let [own, beside] = row();
    if beside.1.size <= own.1.size {
        return [own, beside];
    }
    // Smaller letters beside the name leave it more room, never less.
    row()
}

/// Single-line fitted text. Font sizes only change when content/viewport does.
#[allow(clippy::too_many_arguments)]
pub fn label(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    content: &str,
    x: f32,
    y: f32,
    font: FontSpec,
    color: Color,
    max_w: f32,
) {
    let (fitted, font) = fit(text, content, font, max_w, 0.65);
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        x,
        y,
        &fitted,
        font,
        color,
        None,
    );
}

/// The size at which a text of several lines fits into `width` and `height`,
/// but at least `floor` of its own size.
pub fn paragraph_font(
    text: &mut TextRenderer,
    content: &str,
    mut font: FontSpec,
    (width, height): (f32, f32),
    floor: f32,
) -> FontSpec {
    let step = font.size / 30.0;
    let floor = font.size * floor;
    while font.size > floor && text.measure(content, font, Some(width)).1 > height {
        font.size = (font.size - step).max(floor);
    }
    font
}

/// A text of several lines, smaller where it needs more room than `rect`.
pub fn paragraph(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    content: &str,
    rect: Rect,
    font: FontSpec,
    color: Color,
) {
    let font = paragraph_font(text, content, font, (rect.w, rect.h), 0.65);
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        rect.x,
        rect.y,
        content,
        font,
        color,
        Some(rect.w),
    );
}

/// Fit and center an optional icon plus one line as a single button group.
#[allow(clippy::too_many_arguments)]
pub fn button_content(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    content: &str,
    rect: Rect,
    font: FontSpec,
    color: Color,
    icon: Option<&str>,
) {
    let icon_size = if icon.is_some() {
        font.size * 1.13
    } else {
        0.0
    };
    let gap = if icon.is_some() { font.size * 0.6 } else { 0.0 };
    let available = (rect.w - font.size - icon_size - gap).max(1.0);
    let (fitted, font) = fit(text, content, font, available, 0.65);
    let (tw, th) = text.measure(&fitted, font, None);
    let x = rect.x + (rect.w - tw - icon_size - gap) / 2.0;
    if let Some(icon) = icon {
        draw_icon(
            list,
            icon,
            Rect::new(x, rect.y + (rect.h - icon_size) / 2.0, icon_size, icon_size),
            color,
        );
    }
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        x + icon_size + gap,
        rect.y + (rect.h - th) / 2.0,
        &fitted,
        font,
        color,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn centered(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    content: &str,
    cx: f32,
    y: f32,
    font: FontSpec,
    color: Color,
) {
    let (w, _) = text.measure(content, font, None);
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        cx - w / 2.0,
        y,
        content,
        font,
        color,
        None,
    );
}

pub fn panel(list: &mut DrawList, rect: Rect, scale: f32, accent: Color) {
    let Rect { x, y, w, h } = rect;
    list.glow_rrect(x, y, w, h, 20.0 * scale, accent, 0.18);
    list.gradient(
        x,
        y,
        w,
        h,
        20.0 * scale,
        PANEL.lerp(accent, 0.08),
        PANEL,
        false,
    );
    list.rrect_stroke(x, y, w, h, 20.0 * scale, scale, PANEL_BORDER);
    list.gradient(
        x + w * 0.2,
        y,
        w * 0.6,
        scale,
        0.0,
        accent.with_alpha(0.0),
        accent.with_alpha(0.65),
        true,
    );
}

pub fn atmosphere(list: &mut DrawList, w: f32, h: f32, t_ms: f64) {
    let t = t_ms as f32 / 1000.0;
    let s = viewport_scale(w, h);
    list.soft_light(
        w * 0.2,
        -h * 0.35,
        w * 0.95,
        h * 1.2,
        ACCENT.with_alpha(0.15),
    );
    list.soft_light(-w * 0.3, h * 0.05, w * 0.9, h, ACCENT_HOT.with_alpha(0.10));
    list.soft_light(
        w * 0.55,
        h * 0.35,
        w * 0.7,
        h * 0.7,
        ACCENT2.with_alpha(0.05),
    );
    for i in 0..48 {
        let x = ((i as f32 * 0.618034 + 0.09).fract()) * w;
        let y = ((i as f32 * 0.381966 + 0.06).fract()) * h * 0.89;
        let a = 0.12 + 0.22 * (t * 0.7 + i as f32 * 2.3).sin().powi(2);
        let d = if i % 9 == 0 { 9.0 } else { 2.0 } * s;
        if i % 9 == 0 {
            draw_icon(list, "sparkle", Rect::new(x, y, d, d), GOLD.with_alpha(a));
        } else {
            list.circle(x, y, d, GOLD.with_alpha(a));
        }
    }
}

/// Mirror disco ball: foreshortened facets on a slowly turning sphere, shaded
/// by one key light, with brief glints and reflections drifting around it.
/// It is tinted with `CANTI_GLOW`, which every theme chooses to separate from
/// Canti's ember fabric, so the mascot in front of it never blends in.
/// `t_ms` is the stage clock; Reduced motion passes 0 and the ball stands still.
pub fn disco_ball(list: &mut DrawList, cx: f32, cy: f32, radius: f32, t_ms: f64) {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let tint = CANTI_GLOW;
    let dark = SCRIM.lerp(tint, 0.28);
    let mirror = tint.lerp(Color::WHITE, 0.55);
    let t = t_ms as f32 / 1000.0;
    list.soft_light(
        cx - radius * 1.6,
        cy - radius * 1.6,
        radius * 3.2,
        radius * 3.2,
        tint.with_alpha(0.22),
    );
    // Reflections cast by the facets drift slowly around the ball.
    for i in 0..9 {
        let k = i as f32;
        let angle = k * TAU / 9.0 + t * (0.05 + 0.015 * (i % 3) as f32);
        let reach = radius * (1.35 + 0.22 * (k * 1.7).sin().abs());
        let size = radius * (0.09 + 0.05 * (k * 2.3).cos().abs());
        let x = cx + angle.cos() * reach * 1.25;
        let y = cy + angle.sin() * reach * 0.8;
        list.soft_light(
            x - size,
            y - size,
            size * 2.0,
            size * 2.0,
            mirror.with_alpha(0.16 + 0.1 * ((t * 0.8 + k).sin() * 0.5 + 0.5)),
        );
    }
    // The sphere itself; facet gaps read as dark grout.
    list.gradient(
        cx - radius,
        cy - radius,
        radius * 2.0,
        radius * 2.0,
        radius,
        dark.lerp(tint, 0.25),
        dark,
        false,
    );
    let light = [-0.45_f32, 0.62, 0.64];
    let spin = t * TAU / 40.0;
    let bands = 20;
    let band = PI / bands as f32;
    for b in 0..bands {
        let phi = -FRAC_PI_2 + (b as f32 + 0.5) * band;
        let cols = ((44.0 * phi.cos()).round() as i32).max(6);
        let step = TAU / cols as f32;
        let fh = radius * 2.0 * (band * 0.5).sin() * phi.cos().max(0.3) * 0.84;
        let y = cy - radius * phi.sin();
        for c in 0..cols {
            let offset = if b % 2 == 0 { 0.0 } else { step * 0.5 };
            let theta = (c as f32 * step + spin + offset + PI).rem_euclid(TAU) - PI;
            if theta.abs() > FRAC_PI_2 * 0.96 {
                continue;
            }
            let fw = radius * phi.cos() * step * theta.cos() * 0.84;
            let x = cx + radius * phi.cos() * theta.sin();
            // Keep the silhouette round: drop facets that would poke out.
            let (ex, ey) = (x - cx + fw * 0.5 * theta.sin().signum(), y - cy);
            if ex * ex + (ey.abs() + fh * 0.5).powi(2) > radius * radius * 0.97 {
                continue;
            }
            let n = [phi.cos() * theta.sin(), phi.sin(), phi.cos() * theta.cos()];
            let shade = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
            // Per-tile tone (each mirror reflects something else) and an
            // occasional, brief glint as it turns past the light.
            let seed = (b * 97 + c * 31) as f32;
            let tone = ((seed * 12.9898).sin() * 43758.547).fract().abs();
            let glint = ((t * 1.3 + seed * 0.618).sin() * 0.5 + 0.5).powi(28) * shade;
            let color = dark
                .lerp(mirror, 0.1 + 0.62 * shade + 0.22 * tone)
                .lerp(Color::WHITE, glint);
            list.rrect(
                x - fw * 0.5,
                y - fh * 0.5,
                fw.max(0.5),
                fh.max(0.5),
                fh.min(fw) * 0.2,
                color.with_alpha(0.94),
            );
        }
    }
    // Specular highlight toward the key light.
    list.soft_light(
        cx - radius * 0.72,
        cy - radius * 0.78,
        radius * 0.5,
        radius * 0.5,
        Color::WHITE.with_alpha(0.55),
    );
    for (x, y, d) in [(0.62, -0.92, 0.1), (-1.05, 0.55, 0.075), (0.95, 0.7, 0.06)] {
        draw_icon(
            list,
            "sparkle",
            Rect::new(cx + x * radius, cy + y * radius, d * radius, d * radius),
            GOLD,
        );
    }
}

pub fn score_label(score: i64) -> String {
    let score = score.clamp(0, 10000);
    if score >= 1000 {
        format!("{} {:03}", score / 1000, score % 1000)
    } else {
        score.to_string()
    }
}

/// Analytic, deterministic burst: no allocations, no lasting particles.
#[allow(clippy::too_many_arguments)]
pub fn star_burst(
    list: &mut DrawList,
    x: f32,
    y: f32,
    age_ms: f64,
    scale: f32,
    color: Color,
    count: usize,
    seed: usize,
) {
    let t = (age_ms / 850.0) as f32;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let a = (1.0 - t).powi(2);
    for i in 0..count.min(36) {
        let angle = i as f32 * 2.399963 + seed as f32;
        let reach = (30.0 + (i * 17 % 85) as f32) * scale;
        let dx = angle.cos() * reach * (1.0 - (1.0 - t).powi(3));
        let dy = angle.sin() * reach * 0.65 * (1.0 - (1.0 - t).powi(3));
        let d = (if i % 3 == 0 { 10.0 } else { 3.0 }) * scale * (1.0 - t * 0.6);
        let c = color.with_alpha(a);
        if i % 3 == 0 {
            draw_icon(
                list,
                "sparkle",
                Rect::new(x + dx - d / 2.0, y + dy - d / 2.0, d, d),
                c,
            );
        } else {
            list.circle(x + dx - d / 2.0, y + dy - d / 2.0, d, c);
        }
    }
    let d = (12.0 + 65.0 * t) * scale;
    list.circle_stroke(
        x - d / 2.0,
        y - d / 2.0,
        d,
        scale,
        color.with_alpha(a * 0.55),
    );
}

/// Screen decoration belongs above ambient animation but below collage video.
/// Foreground menus and player fields are emitted separately.
pub fn screen_decoration(
    list: &mut DrawList,
    state: crate::AppState,
    players: usize,
    w: f32,
    h: f32,
) {
    let s = viewport_scale(w, h);
    match state {
        crate::AppState::MainMenu | crate::AppState::ConfirmQuit => disco_ball(
            list,
            w * 0.76,
            h * 0.45,
            175.0 * s,
            crate::stage::current().map_or(0., |f| if f.policy.reduced() { 0. } else { f.time_ms }),
        ),
        crate::AppState::PlayerSelect if players <= 2 => disco_ball(
            list,
            w * 0.78,
            h * 0.57,
            138.0 * s,
            crate::stage::current().map_or(0., |f| if f.policy.reduced() { 0. } else { f.time_ms }),
        ),
        _ => {}
    }
}

/// Who made the game must be easy to see, so the first pages say it.
pub const MADE_WITH_AI: &str = "Program, texts and pictures made with AI";

/// Main menu and settings share surfaces, typography, and focus treatment.
#[allow(clippy::too_many_arguments)]
pub fn menu(
    menu: &crate::MenuList,
    title: &str,
    hint: &str,
    values: &[String],
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<crate::pointer::HitRegion>,
) {
    let s = viewport_scale(w, h);
    let main = title == crate::GAME_NAME;
    let x = w * 0.07;
    let row_w = if main { 380.0 * s } else { w * 0.77 };
    if main {
        label(
            text,
            gpu,
            list,
            crate::GAME_NAME,
            x,
            30.0 * s,
            FontSpec::heading(31.0 * s),
            TEXT,
            400.0 * s,
        );
        label(
            text,
            gpu,
            list,
            crate::mascot::tagline(),
            x,
            137.0 * s,
            FontSpec::body(15.0 * s),
            TEXT_DIM,
            w * 0.55,
        );
        label(
            text,
            gpu,
            list,
            tr("Tonight, the stage"),
            x,
            174.0 * s,
            FontSpec::heading(66.0 * s),
            TEXT,
            w * 0.6,
        );
        label(
            text,
            gpu,
            list,
            tr("belongs to you."),
            x,
            250.0 * s,
            FontSpec::heading(66.0 * s),
            ACCENT,
            w * 0.6,
        );
        label(
            text,
            gpu,
            list,
            tr(if crate::mascot::gone() {
                "The microphone is ready. Are you?"
            } else {
                "Canti is ready. Are you?"
            }),
            x,
            343.0 * s,
            FontSpec::body(23.0 * s),
            TEXT_DIM,
            w * 0.55,
        );
    } else {
        label(
            text,
            gpu,
            list,
            tr("MAKE IT YOURS"),
            x,
            36.0 * s,
            FontSpec::body(14.0 * s),
            TEXT_DIM,
            w * 0.8,
        );
        label(
            text,
            gpu,
            list,
            title,
            x,
            61.0 * s,
            FontSpec::heading(50.0 * s),
            TEXT,
            w * 0.8,
        );
    }
    let top = if main { 394.0 * s } else { 151.0 * s };
    let row_h = if main {
        48.0
    } else {
        ((h / s - 190.0) / menu.items.len().max(1) as f32 - 10.0).min(59.0)
    } * s;
    for (i, (caption, icon)) in menu.items.iter().enumerate() {
        let group_start = list.items.len();
        let y = top + i as f32 * (row_h + if main { 8.0 } else { 10.0 } * s);
        use crate::pointer::{Action, HitRegion};
        let row = HitRegion::new(Rect::new(x, y, row_w, row_h), Action::Menu(i));
        hits.push(row.rounded(15.0 * s));
        if !main && i > 0 && caption != "Meet Canti" {
            let d = 32.0 * s;
            for (rx, delta) in [(x + row_w - 88.0 * s, -1), (x + row_w - 40.0 * s, 1)] {
                hits.push(HitRegion::new(
                    Rect::new(rx, y, d, row_h),
                    Action::Setting(i, delta),
                ));
            }
        }
        let selected = i == menu.cursor;
        if selected {
            crate::motion::mark_focus(
                crate::pointer::Action::Menu(i),
                Rect::new(x, y, row_w, row_h),
                15.0 * s,
            );
        }
        // The accent fill marks the selection and crosses over to a new one.
        let fill = crate::motion::fill(Action::Menu(i), selected);
        // Labels switch in one step: blended, light and dark ink meet in a gray
        // that cannot be read on the half-filled row.
        let filled = fill > 0.75;
        let ink = if filled { SCRIM } else { TEXT };
        if fill < 1.0 {
            list.gradient(x, y, row_w, row_h, 15.0 * s, SURFACE_SOFT, SURFACE, true);
            list.rrect_stroke(x, y, row_w, row_h, 15.0 * s, s, PANEL_BORDER);
        }
        if fill > 0.0 {
            list.glow_rrect(x, y, row_w, row_h, 15.0 * s, ACCENT, 0.3 * fill);
            list.gradient(
                x,
                y,
                row_w,
                row_h,
                15.0 * s,
                ACCENT.with_alpha(fill),
                ACCENT.lerp(ACCENT_HOT, 0.18).with_alpha(fill),
                true,
            );
        }
        if main {
            button_content(
                text,
                gpu,
                list,
                tr(caption),
                Rect::new(x, y, row_w, row_h),
                FontSpec::body(23.0 * s),
                ink,
                Some(icon),
            );
            crate::motion::mark_group(
                group_start,
                list.items.len(),
                i,
                Rect::new(x, y, row_w, row_h),
                Action::Menu(i),
            );
            continue;
        }
        let language_icon;
        let icon = if caption == "Language" {
            language_icon = format!("flag_{}", crate::i18n::language().code());
            language_icon.as_str()
        } else {
            icon.as_str()
        };
        draw_icon(
            list,
            icon,
            Rect::new(
                x + 22.0 * s,
                y + (row_h - 26.0 * s) / 2.0,
                26.0 * s,
                26.0 * s,
            ),
            if filled { SCRIM } else { ACCENT },
        );
        let cy = y + (row_h - 23.0 * s) / 2.0;
        let available = if values.get(i).is_some_and(|v| !v.is_empty()) {
            row_w * 0.40
        } else {
            row_w - 96.0 * s
        };
        label(
            text,
            gpu,
            list,
            tr(caption),
            x + 68.0 * s,
            cy,
            FontSpec::body(23.0 * s),
            ink,
            available,
        );
        if let Some(value) = values.get(i).filter(|v| !v.is_empty()) {
            let font = FontSpec::body(21.0 * s);
            let (vw, _) = text.measure(value, font, None);
            let max = row_w * 0.36;
            label(
                text,
                gpu,
                list,
                value,
                x + row_w - 105.0 * s - vw.min(max),
                cy + 2.0 * s,
                font,
                if filled { SCRIM } else { TEXT_DIM },
                max,
            );
        }
        if !main && i > 0 && caption != "Meet Canti" {
            for (rx, icon) in [
                (x + row_w - 88.0 * s, "arrow_left"),
                (x + row_w - 40.0 * s, "arrow_right"),
            ] {
                draw_icon(
                    list,
                    icon,
                    Rect::new(
                        rx + 6.0 * s,
                        y + (row_h - 20.0 * s) / 2.0,
                        20.0 * s,
                        20.0 * s,
                    ),
                    ink,
                );
            }
        }
        crate::motion::mark_group(
            group_start,
            list.items.len(),
            i,
            Rect::new(x, y, row_w, row_h),
            Action::Menu(i),
        );
    }
    label(
        text,
        gpu,
        list,
        hint,
        x,
        h - 42.0 * s,
        FontSpec::body(17.0 * s),
        TEXT_DIM,
        if main { w * 0.48 } else { w * 0.86 },
    );
    if main {
        let font = FontSpec::body(15.0 * s);
        let (notice, font) = fit(text, tr(MADE_WITH_AI), font, w * 0.36, 0.65);
        let (width, _) = text.measure(&notice, font, None);
        let left = w * 0.93 - width;
        label(
            text,
            gpu,
            list,
            &notice,
            left,
            h - 40.0 * s,
            font,
            TEXT_DIM,
            width + 1.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_shrink_first_and_then_end_in_an_ellipsis() {
        let mut text = TextRenderer::new();
        let font = FontSpec::body(20.0);
        let title = "A synthetic title that is much too long for its place";
        let full = text.measure(title, font, None).0;
        assert_eq!(fit(&mut text, title, font, full, 0.65).0, title);
        let (whole, smaller) = fit(&mut text, title, font, full * 0.8, 0.65);
        assert_eq!(whole, title);
        assert!((14.0..=16.0).contains(&smaller.size));
        for (value, room) in [(title, full * 0.3), ("மீண்டும் தொடங்கு", 60.0), ("", 0.0)]
        {
            let (short, smallest) = fit(&mut text, value, font, room, 0.65);
            assert!(text.measure(&short, smallest, None).0 <= room, "{short}");
            assert!(value.is_empty() || short.ends_with('…'), "{short}");
            // One more character would not fit.
            let kept = short.trim_end_matches('…').chars().count();
            let more: String = value.chars().take(kept + 2).collect();
            assert!(value.is_empty() || text.measure(&more, smallest, None).0 > room * 0.9);
        }
        // Without any room something is left to see.
        assert_eq!(fit(&mut text, title, font, 1.0, 0.65).0, "A…");
        assert_eq!(fit(&mut text, "A", font, 1.0, 0.65).0, "A");
    }

    #[test]
    fn the_name_of_a_singer_matters_more_than_the_part() {
        let mut text = TextRenderer::embedded_only();
        let (short, long) = ("Ann", "Maximiliane-Charlotte");
        let choir = "The Northern Lighthouse Choir";
        // The room on a score card, and beside a notice in the count-in.
        for (name_size, part_size, room) in [(19.0, 18.0, 202.0), (20.0, 16.0, 136.0)] {
            for s in [0.5, 1.0, 3.0] {
                let fonts = [name_size, part_size].map(|size: f32| FontSpec::body(size * s));
                let (room, gap) = (room * s, 10.0 * s);
                let mut row = |name, part| {
                    let row = [(name, fonts[0]), (part, fonts[1])];
                    let [own, beside] = name_and_part(&mut text, row, room, gap);
                    let at = format!("{name} {part} {s}: {own:?} {beside:?}");
                    assert!(own.2 + gap + beside.2 <= room + 0.01, "{at}");
                    assert!(own.1.size >= beside.1.size, "{at}");
                    let wide = own.2 >= (room - gap) * 0.55;
                    assert!(wide || own.0 == name, "{at}");
                    (own, beside)
                };
                // What fits has its full size.
                let (own, beside) = row(short, "Part 1");
                assert_eq!((&*own.0, &*beside.0), (short, "Part 1"));
                assert_eq!([own.1.size, beside.1.size], fonts.map(|font| font.size));
                // The name of a part gives way, but not its number.
                let (own, beside) = row(short, choir);
                assert_eq!((&*own.0, own.1.size), (short, fonts[0].size));
                assert!(beside.0.ends_with('…'));
                for part in ["Part 2", "Stimme 2", "Партія 2"] {
                    assert_eq!(row(long, part).1 .0, part);
                }
                // No length of either text turns the order around.
                for name in (1..=long.len()).step_by(3) {
                    for part in 1..=choir.len() {
                        row(&long[..name], &choir[..part]);
                    }
                }
            }
        }
    }
}
