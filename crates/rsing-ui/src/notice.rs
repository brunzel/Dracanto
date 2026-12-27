//! A short message over the singing screen. It takes no key and stops nothing.

use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT, ON_SCRIM, SCRIM,
};

use crate::starlight::fit_width;
use crate::viewport_scale;

/// Where a message of this width stands: in the middle, below the title.
fn place(width: f32, w: f32, h: f32) -> Rect {
    let s = viewport_scale(w, h);
    Rect::new((w - width) / 2.0, 92.0 * s, width, 42.0 * s)
}

/// `message` is translated already.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    icon: &str,
    message: &str,
    alpha: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    if alpha <= 0.0 {
        return;
    }
    let s = viewport_scale(w, h);
    let room = w * 0.8 - 72.0 * s;
    let (message, font, width) = fit_width(text, message, FontSpec::body(19.0 * s), room, 0.6);
    let r = place(width + 72.0 * s, w, h);
    let start = list.items.len();
    list.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, SCRIM.with_alpha(0.78));
    let side = 22.0 * s;
    let icon_rect = Rect::new(r.x + 18.0 * s, r.centery() - side / 2.0, side, side);
    draw_icon(list, icon, icon_rect, ACCENT);
    let height = text.measure(&message, font, None).1;
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        (r.x + 50.0 * s).round(),
        r.centery() - height / 2.0,
        &message,
        font,
        ON_SCRIM,
        None,
    );
    list.present_since(start, [0.0, 0.0], alpha);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_stands_in_the_middle_of_every_window() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (1024.0, 768.0)] {
            let r = place(w * 0.8, w, h);
            assert!((r.centerx() - w / 2.0).abs() < 0.5);
            assert!(r.x >= 0.0 && r.right() <= w && r.bottom() < h * 0.25);
        }
    }

    #[test]
    fn a_long_message_stays_inside_the_window() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut list = DrawList::new();
        let long = "camera ".repeat(60);
        draw(
            "camera", &long, 1.0, &mut text, &gpu, &mut list, 1280.0, 720.0,
        );
        assert!(!list.items.is_empty());
        for item in &list.items {
            let [x, _, w, _] = item.pos_size;
            assert!(x >= 0.0 && x + w <= 1280.0, "{x} + {w}");
        }
        let mut hidden = DrawList::new();
        draw(
            "camera",
            &long,
            0.0,
            &mut text,
            &gpu,
            &mut hidden,
            1280.0,
            720.0,
        );
        assert!(hidden.items.is_empty());
    }
}
