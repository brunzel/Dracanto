//! Challenge screens in the shared authored 1280×720 coordinate system.
use crate::{
    challenge::Setup,
    i18n::{message, tr},
    party_screen::Target,
    pointer::{Action, Command, HitRegion},
    rules::{Mode, Verdict},
    starlight,
};
use rsing_render::*;

/// Album artwork shares the disc's center and reveal motion in the song card.
pub fn song_cover_bounds(w: f32, h: f32, age_ms: f64) -> Rect {
    let scale = crate::viewport_scale(w, h);
    let age_ms = if crate::motion::policy().reduced() {
        1000.
    } else {
        age_ms
    };
    let lift = 7.0 * (1.0 - (age_ms / 450.0).clamp(0.0, 1.0) as f32).powi(3);
    let r = crate::contest_screen::cover(None);
    Rect::new(
        (w - 1280.0 * scale) / 2.0 + r.x * scale,
        (r.y + lift) * scale,
        r.w * scale,
        r.h * scale,
    )
}

struct Canvas<'a> {
    gpu: &'a Gpu,
    text: &'a mut TextRenderer,
    list: &'a mut DrawList,
    hits: &'a mut Vec<HitRegion>,
    scale: f32,
    left: f32,
}
impl Canvas<'_> {
    fn rect(&self, [x, y, w, h]: [f32; 4]) -> Rect {
        Rect::new(
            self.left + x * self.scale,
            y * self.scale,
            w * self.scale,
            h * self.scale,
        )
    }
    fn label(&mut self, value: &str, x: f32, y: f32, size: f32, width: f32, color: Color) {
        starlight::label(
            self.text,
            self.gpu,
            self.list,
            value,
            self.left + x * self.scale,
            y * self.scale,
            FontSpec::body(size * self.scale),
            color,
            width * self.scale,
        );
    }
    fn icon(&mut self, icon: &str, bounds: [f32; 4], color: Color) {
        draw_icon(self.list, icon, self.rect(bounds), color);
    }
    fn panel(&mut self, bounds: [f32; 4], color: Color) {
        starlight::panel(self.list, self.rect(bounds), self.scale, color);
    }
    fn content(
        &mut self,
        value: &str,
        bounds: [f32; 4],
        size: f32,
        color: Color,
        icon: Option<&str>,
    ) {
        starlight::button_content(
            self.text,
            self.gpu,
            self.list,
            value,
            Rect::new(
                self.left + bounds[0] * self.scale,
                bounds[1] * self.scale,
                bounds[2] * self.scale,
                bounds[3] * self.scale,
            ),
            FontSpec::body(size * self.scale),
            color,
            icon,
        );
    }
    fn button(
        &mut self,
        value: &str,
        icon: &str,
        bounds: [f32; 4],
        action: Action,
        primary: bool,
        focused: bool,
    ) {
        let r = self.rect(bounds);
        let s = self.scale;
        if primary {
            self.list
                .glow_rrect(r.x, r.y, r.w, r.h, 15.0 * s, ACCENT, 0.25);
            self.list.gradient(
                r.x,
                r.y,
                r.w,
                r.h,
                15.0 * s,
                ACCENT,
                ACCENT.lerp(ACCENT_HOT, 0.18),
                true,
            );
        } else {
            self.list.rrect(r.x, r.y, r.w, r.h, 15.0 * s, SURFACE);
            self.list
                .rrect_stroke(r.x, r.y, r.w, r.h, 15.0 * s, s, PANEL_BORDER);
        }
        if focused {
            crate::motion::mark_focus(action, r, 15.0 * s);
        }
        let ink = if primary { SCRIM } else { TEXT };
        if value.is_empty() {
            draw_icon(
                self.list,
                icon,
                Rect::new(
                    r.centerx() - 12.0 * s,
                    r.centery() - 12.0 * s,
                    24.0 * s,
                    24.0 * s,
                ),
                ink,
            );
        } else {
            self.content(value, bounds, 21.0, ink, Some(icon));
        }
        self.hits.push(HitRegion::new(r, action).rounded(15.0 * s));
    }
}

pub fn setup_page(
    setup: &Setup,
    microphones: Option<usize>,
    phones: &[String],
    notice: Option<&str>,
    canvas: &mut crate::stats::Canvas<'_>,
) {
    let mut c = Canvas {
        gpu: canvas.gpu,
        text: canvas.text,
        list: canvas.list,
        hits: canvas.hits,
        scale: canvas.scale,
        left: canvas.left,
    };
    draw_setup(&mut c, setup, microphones, phones, notice);
}

fn draw_setup(
    c: &mut Canvas<'_>,
    setup: &Setup,
    microphones: Option<usize>,
    phones: &[String],
    notice: Option<&str>,
) {
    let layout = setup.players.layout();
    let n = setup.players.num_players;
    let lineup = setup.lineup();
    let songs = crate::party_screen::range(&lineup.songs_of(setup.rounds));
    let mut header = crate::stats::Canvas {
        gpu: c.gpu,
        text: c.text,
        list: c.list,
        hits: c.hits,
        scale: c.scale,
        left: c.left,
    };
    let tint = crate::mode_cards::emblem(
        crate::menu::Entry::Challenge,
        Rect::new(80.0, 6.0, 78.0, 68.0),
        &mut header,
    );
    c.label(tr("Challenge"), 171.0, 5.0, 17.0, 650.0, tint);
    c.label(
        tr("Everybody against everybody"),
        171.0,
        25.0,
        32.0,
        650.0,
        TEXT,
    );
    use crate::party_screen::Count;
    for (offset, field, number) in [
        (0, Count::Participants, n.to_string()),
        (1, Count::Together, setup.singers.to_string()),
        (2, Count::SongsEach, songs),
        (3, Count::Rounds, setup.rounds.to_string()),
    ] {
        let focus = n + offset;
        let mut controls = crate::stats::Canvas {
            gpu: c.gpu,
            text: c.text,
            list: c.list,
            hits: c.hits,
            scale: c.scale,
            left: c.left,
        };
        let change = |delta| Action::Party(Target::Single(offset, delta));
        field.draw(
            &mut controls,
            layout.bounds(focus),
            &number,
            [change(-1), Action::SetupAdjust(focus), change(1)],
            setup.players.focus == focus,
            setup.players.adjusting,
        );
    }
    let phone = crate::party_screen::phone_button();
    let mic_label = crate::party_screen::microphone_button(setup.players.focus < n);
    for (offset, label, icon) in [
        (7, tr("League"), "arrow_right"),
        (8, phone.as_str(), "phone"),
        (9, mic_label.as_str(), "mic"),
    ] {
        c.button(
            label,
            icon,
            layout.bounds(n + offset),
            Action::Party(Target::Single(offset, 0)),
            false,
            setup.players.focus == n + offset,
        );
    }
    let limit = crate::party_screen::limit_line(&lineup, microphones, setup.players.focus == n + 1);
    let status = if limit.is_empty() {
        tr("Everyone sings for their own points")
    } else {
        &limit
    };
    c.label(status, 80.0, 202.0, 19.0, 1120.0, TEXT_DIM);
    for i in 0..n {
        let [x, y, width, height] = layout.bounds(i);
        let accent = PLAYER_COLORS[i % PLAYER_COLORS.len()];
        c.panel([x, y, width, height], accent);
        let r = c.rect(layout.bounds(i));
        if i == setup.players.focus {
            c.list
                .rrect_stroke(r.x, r.y, r.w, r.h, 20.0 * c.scale, 2.0 * c.scale, ACCENT2);
        }
        let name = if setup.players.names[i].is_empty() {
            setup.players.guest(i)
        } else {
            setup.players.names[i].clone()
        };
        let phone = phones.contains(&name);
        c.icon(
            if phone { "phone" } else { "users" },
            [x + 14.0, y + 12.0, 20.0, 20.0],
            accent,
        );
        c.label(&name, x + 45.0, y + 9.0, 20.0, width - 64.0, TEXT);
        c.hits
            .push(HitRegion::new(r, Action::Player(i)).rounded(20.0 * c.scale));
    }
    if let Some(notice) = notice {
        c.label(
            &crate::party_screen::setup_notice(notice),
            80.0,
            567.0,
            20.0,
            1120.0,
            DANGER,
        );
    }
    c.button(
        tr("Let's go!"),
        "play",
        layout.bounds(setup.players.start_focus()),
        Action::Command(Command::Confirm),
        true,
        setup.players.focus == setup.players.start_focus(),
    );
    c.button(
        tr("Back"),
        "arrow_left",
        layout.bounds(setup.players.start_focus() + 1),
        Action::Command(Command::Back),
        false,
        setup.players.focus == setup.players.start_focus() + 1,
    );
    c.button(
        tr("Options"),
        "gear",
        layout.bounds(setup.options_focus()),
        Action::Party(Target::ChallengeOptions),
        false,
        setup.players.focus == setup.options_focus(),
    );
    c.content(
        &setup.players.setup_hint(),
        [80.0, 681.0, 1120.0, 24.0],
        17.0,
        TEXT_DIM,
        None,
    );
}

/// What the table says about the last round below its two scores: the mode, the
/// hits of both singers if it counts them, and that nobody won.
pub(crate) fn round_line(mode: Mode, verdict: Option<&Verdict>, nobody_won: bool) -> String {
    let mut parts = vec![tr(mode.name()).to_string()];
    if let Some(verdict) = verdict {
        if let Some(marks) = &verdict.marks {
            let marks: Vec<_> = marks.iter().map(|n| n.to_string()).collect();
            parts.push(message("Hits: {n}", &[("n", marks.join("–"))]));
        }
        if nobody_won {
            parts.push(tr("Nobody wins this round.").into());
        }
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_says_how_the_last_round_ended() {
        let mut verdict = Verdict {
            marks: Some(vec![3, 2]),
            ..Default::default()
        };
        let line =
            |verdict: &Verdict, nobody| round_line(Mode::PitchPerfect, Some(verdict), nobody);
        assert_eq!(line(&verdict, false), "Pitch Perfect · Hits: 3–2");
        verdict.marks = Some(vec![0, 0]);
        let nobody = "Pitch Perfect · Hits: 0–0 · Nobody wins this round.";
        assert_eq!(line(&verdict, true), nobody);
        // By score the table counts the points, so somebody can win all the same.
        assert_eq!(line(&verdict, false), "Pitch Perfect · Hits: 0–0");
        assert_eq!(round_line(Mode::Duel, None, false), tr(Mode::Duel.name()));
    }
}
