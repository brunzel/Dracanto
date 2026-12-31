//! The page that shows how good a chart is: a value for every aspect, some
//! numbers, and the mistakes with their places.

use crate::inks::good;
use rsing_format::quality::{Aspect, ChartReport};
use rsing_render::*;

use crate::editor::mistake;
use crate::i18n::{message, numbered, tr};
use crate::pointer::{Action, HitRegion};
use crate::starlight::{self, panel};
use crate::stats::Canvas;
use crate::viewport_scale;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    /// Open the chart in the song editor.
    Edit,
    Scroll(i32),
}

/// Lines of the list of mistakes that are seen at once.
const LINES: usize = 11;
const LINE_H: f32 = 27.0;

#[derive(Default)]
pub struct ChartCheck {
    /// Title and artist.
    pub song: String,
    /// `None` until the file is read. An error is already translated.
    pub report: Option<Result<ChartReport, String>>,
    /// Why the editor cannot open the chart, already translated.
    pub refusal: Option<String>,
    /// The song list puts a medley together, and nothing is edited meanwhile.
    pub for_medley: bool,
    lines: Vec<String>,
    top: usize,
}

impl ChartCheck {
    pub fn new(song: String) -> Self {
        Self {
            song,
            ..Self::default()
        }
    }

    /// `missing` are the files that the chart names and that do not exist.
    pub fn show(
        &mut self,
        report: Result<ChartReport, String>,
        refusal: Option<String>,
        missing: &[String],
    ) {
        self.refusal = refusal;
        if let Ok(report) = &report {
            self.lines = findings(report, self.refusal.as_deref(), missing);
        }
        self.report = Some(report);
        self.top = 0;
    }

    /// Whether the chart can be opened in the song editor from here.
    pub fn offers_editor(&self) -> bool {
        let readable = matches!(&self.report, Some(Ok(_))) && self.refusal.is_none();
        readable && !self.for_medley
    }

    pub fn scroll(&mut self, lines: i32) {
        let last = self.lines.len().saturating_sub(LINES) as i64;
        self.top = (self.top as i64 + i64::from(lines)).clamp(0, last) as usize;
    }
}

/// `#TAGS` from the warnings that begin like this. Their text is for the log.
fn tags(warnings: &[String], start: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for warning in warnings.iter().filter(|w| w.starts_with(start)) {
        // Two names for one tag stand together: #AUDIO/#MP3.
        let tag = warning.split([' ', '(', ')']).find(|w| w.starts_with('#'));
        if let Some(tag) = tag.map(str::to_string) {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
    tags
}

/// Everything that is worth a line, the mistakes first.
fn findings(report: &ChartReport, refusal: Option<&str>, missing: &[String]) -> Vec<String> {
    let mut lines: Vec<String> = refusal.map(str::to_string).into_iter().collect();
    let files = missing.iter();
    lines.extend(files.map(|name| message("File missing: {name}", &[("name", name.clone())])));
    let duet = report.duet;
    lines.extend(report.problems.iter().map(|problem| mistake(problem, duet)));
    for (start, text) in [
        ("missing", "Missing tags: {tags}"),
        ("unknown tag", "Tags without a meaning: {tags}"),
    ] {
        let tags = tags(&report.warnings, start).join(", ");
        if !tags.is_empty() {
            lines.push(message(text, &[("tags", tags)]));
        }
    }
    lines
}

pub fn aspect_name(aspect: Aspect) -> &'static str {
    match aspect {
        Aspect::Syntax => "No mistakes in the notes",
        Aspect::Bpm => "Fine beats (BPM)",
        Aspect::Gaps => "Rests between notes",
        Aspect::Jumps => "No jumps without a rest",
        Aspect::Scores => "Best results so far",
    }
}

/// Green, yellow or red, by the value in percent.
fn color(value: f64) -> Color {
    if value >= 75.0 {
        good()
    } else if value >= 45.0 {
        GOLD
    } else {
        DANGER
    }
}

pub fn draw(
    check: &ChartCheck,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = viewport_scale(w, h);
    let mut c = Canvas {
        gpu,
        text,
        list,
        hits,
        scale: s,
        left: (w - 1280.0 * s) / 2.0,
    };
    heading(&mut c, tr("Check of the chart"), &check.song);
    match &check.report {
        None => c.label(tr("Loading…"), 60.0, 330.0, 22.0, 1160.0, TEXT_DIM),
        Some(Err(error)) => c.label(error, 60.0, 330.0, 22.0, 1160.0, DANGER),
        Some(Ok(report)) => {
            draw_values(&mut c, report);
            draw_numbers(&mut c, report);
            draw_findings(&mut c, check);
        }
    }
    let back = Action::ChartCheck(Target::Back);
    c.button(
        &crate::pad::caption("Esc", tr("Back")),
        [60.0, 640.0, 200.0, 44.0],
        back,
        false,
    );
    if check.offers_editor() {
        let edit = Action::ChartCheck(Target::Edit);
        let place = [280.0, 640.0, 340.0, 44.0];
        c.button(
            &crate::pad::caption("Enter", tr("Open the song editor")),
            place,
            edit,
            true,
        );
    }
    if check.lines.len() > LINES {
        let hint = crate::pad::hint("Up/Down = scroll   PgUp/PgDn = page");
        c.label(&hint, 650.0, 653.0, 16.0, 570.0, TEXT_DIM);
    }
}

/// `#BPM` without zeros at the end.
pub(crate) fn bpm_text(bpm: f64) -> String {
    let text = format!("{bpm:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The heading of a page with one line below it.
pub(crate) fn heading(c: &mut Canvas<'_>, title: &str, below: &str) {
    let s = c.scale;
    let font = FontSpec::heading(44.0 * s);
    let x = c.left + 60.0 * s;
    let width = 1160.0 * s;
    starlight::label(c.text, c.gpu, c.list, title, x, 26.0 * s, font, TEXT, width);
    c.label(below, 60.0, 90.0, 20.0, 1160.0, TEXT_DIM);
}

fn draw_values(c: &mut Canvas<'_>, report: &ChartReport) {
    let s = c.scale;
    let total = report.quality.total();
    let whole = c.rect(60.0, 134.0, 560.0, 480.0);
    panel(c.list, whole, s, color(total));
    c.label(tr("Quality"), 88.0, 160.0, 26.0, 280.0, TEXT);
    let value = format!("{total:.0} %");
    c.label(&value, 470.0, 150.0, 40.0, 130.0, color(total));
    for (i, aspect) in Aspect::ALL.into_iter().enumerate() {
        let y = 228.0 + i as f32 * 74.0;
        let value = report.quality.of(aspect);
        c.label(tr(aspect_name(aspect)), 88.0, y, 19.0, 330.0, TEXT);
        let weight = aspect.weight() as usize;
        c.label(&format!("× {weight}"), 428.0, y, 17.0, 50.0, TEXT_MUTED);
        let shown = format!("{value:.0} %");
        c.label(&shown, 510.0, y, 19.0, 90.0, color(value));
        let bar = c.rect(88.0, y + 33.0, 504.0, 10.0);
        let radius = bar.h / 2.0;
        c.list
            .rrect(bar.x, bar.y, bar.w, bar.h, radius, SURFACE_SOFT);
        let full = bar.w * (value / 100.0).clamp(0.0, 1.0) as f32;
        if full > bar.h {
            c.list
                .rrect(bar.x, bar.y, full, bar.h, radius, color(value));
        }
    }
}

fn draw_numbers(c: &mut Canvas<'_>, report: &ChartReport) {
    let s = c.scale;
    let whole = c.rect(640.0, 134.0, 580.0, 128.0);
    panel(c.list, whole, s, ACCENT2);
    let golden = format!("{} ({:.0} %)", report.golden, report.golden_share());
    let numbers = [
        ("BPM", bpm_text(report.bpm)),
        ("Lines", report.lines.to_string()),
        ("Notes", report.notes.to_string()),
        ("Golden notes", golden),
        ("Notes without a rest", report.touching.to_string()),
        ("Jumps", report.jumping.to_string()),
    ];
    for (i, (name, value)) in numbers.iter().enumerate() {
        let (x, y) = (
            662.0 + (i % 3) as f32 * 182.0,
            150.0 + (i / 3) as f32 * 52.0,
        );
        c.label(tr(name), x, y, 14.0, 172.0, TEXT_DIM);
        c.label(value, x, y + 18.0, 20.0, 172.0, TEXT);
    }
}

fn draw_findings(c: &mut Canvas<'_>, check: &ChartCheck) {
    let s = c.scale;
    let whole = c.rect(640.0, 278.0, 580.0, 336.0);
    let count = check.lines.len();
    panel(c.list, whole, s, if count == 0 { good() } else { GOLD });
    if count == 0 {
        let text = tr("No mistakes were found.");
        c.label(text, 662.0, 300.0, 19.0, 536.0, TEXT);
        return;
    }
    let shown = check.lines.iter().skip(check.top).take(LINES);
    for (i, line) in shown.enumerate() {
        let y = 296.0 + i as f32 * LINE_H;
        c.label(line, 662.0, y, 16.0, 500.0, TEXT);
    }
    if count > LINES {
        for (y, lines, icon) in [(290.0, -1, "arrow_up"), (566.0, 1, "arrow_down")] {
            let place = c.rect(1174.0, y, 34.0, 34.0);
            let inset = 8.0 * s;
            let (side, x, y) = (place.w - 2.0 * inset, place.x + inset, place.y + inset);
            draw_icon(c.list, icon, Rect::new(x, y, side, side), ACCENT);
            let action = Action::ChartCheck(Target::Scroll(lines * 5));
            c.hits.push(HitRegion::new(place, action));
        }
        let more = numbered("{n} in all", count);
        c.label(&more, 662.0, 594.0, 13.0, 300.0, TEXT_MUTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::quality::examine;

    fn report(chart: &str) -> ChartReport {
        examine(chart.as_bytes(), [None; 3])
    }

    #[test]
    fn a_line_names_the_mistake_and_the_tags() {
        let chart = "#TITLE:A\n#BPM:240\n#FOOBAR:1\n: 0 4 0 la\n: 2 4 0 la\nE\n";
        let lines = findings(&report(chart), None, &["gone.jpg".into()]);
        assert!(lines[0].contains("gone.jpg"), "{lines:?}");
        assert!(lines[1].starts_with("Line 1, note 1:"), "{lines:?}");
        let tags = lines[lines.len() - 2..].join("|");
        assert!(tags.contains("#ARTIST"), "{tags}");
        assert!(tags.contains("#AUDIO/#MP3"), "{tags}");
        assert!(tags.contains("#FOOBAR"), "{tags}");
        assert!(!tags.contains("missing audio"), "nothing from the log");
    }

    #[test]
    fn the_editor_is_offered_only_where_it_opens() {
        let mut check = ChartCheck::new("Song".into());
        assert!(!check.offers_editor(), "still loading");
        let chart = "#TITLE:A\n#BPM:240\n: 0 4 0 la\nE\n";
        check.show(Ok(report(chart)), None, &[]);
        assert!(check.offers_editor());
        crate::pad::set_look(Some(crate::pad::Look::default()));
        assert!(check.offers_editor(), "a controller can edit too");
        crate::pad::set_look(None);
        check.for_medley = true;
        assert!(!check.offers_editor(), "not for a medley");
        check.for_medley = false;
        check.show(Ok(report(chart)), Some("damaged".into()), &[]);
        assert!(!check.offers_editor());
    }

    #[test]
    fn a_long_list_can_be_scrolled_to_its_end_and_no_further() {
        let mut check = ChartCheck::new("Song".into());
        let notes: String = (0..30).map(|i| format!(": {i} 4 0 la\n")).collect();
        let chart = format!("#TITLE:A\n#ARTIST:B\n#MP3:a.mp3\n#BPM:240\n{notes}E\n");
        check.show(Ok(report(&chart)), None, &[]);
        assert!(check.lines.len() > LINES);
        check.scroll(-3);
        assert_eq!(check.top, 0);
        check.scroll(1000);
        assert_eq!(check.top, check.lines.len() - LINES);
    }

    #[test]
    fn every_aspect_has_its_own_name() {
        for a in Aspect::ALL {
            for b in Aspect::ALL {
                assert_eq!(a == b, aspect_name(a) == aspect_name(b));
            }
        }
    }
}
