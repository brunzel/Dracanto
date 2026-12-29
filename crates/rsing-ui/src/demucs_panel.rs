//! Settings for local separation. Only an explicit second choice can request data.
use crate::{
    i18n::tr,
    list_panel::{Cursor, Line, Press, View},
};
#[derive(Default, Hash, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Checking,
    Menu,
    Confirm,
    Url(String),
    Download(u8),
    Benchmark {
        percent: u8,
        seconds: u64,
    },
}
#[derive(Default, Hash)]
pub struct DemucsPanel {
    pub page: Page,
    pub cursor: Cursor,
    pub installed: bool,
    pub enabled: bool,
    pub too_slow: bool,
    pub benchmark_after_download: bool,
    pub has_sample: bool,
    pub url: String,
    pub song: String,
    pub result: Option<String>,
    pub notice: Option<&'static str>,
    pub playing: Option<bool>,
}
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Stay,
    Close,
    Download,
    Run,
    Set(bool),
    Save(String),
    Play(bool),
    Stop,
    Next,
}
impl DemucsPanel {
    pub fn edit(&mut self, text: &str) {
        if let Page::Url(s) = &mut self.page {
            if s.len() + text.len() <= 2048 && text.chars().all(|c| c.is_ascii_graphic()) {
                s.push_str(text)
            }
        }
    }
    pub fn show(&mut self, page: Page) {
        self.cursor = Cursor::default();
        self.notice = None;
        self.page = page;
    }
    pub fn go(&mut self, row: usize) -> bool {
        if row >= self.count() {
            return false;
        }
        let same = self.cursor.at == row;
        self.cursor.go(row, self.count());
        // The preview controls are actions. A new selection must act immediately.
        same || (self.page == Page::Menu && row >= 4)
    }
    fn count(&self) -> usize {
        match self.page {
            Page::Confirm => 2,
            Page::Menu => {
                if self.has_sample {
                    7
                } else {
                    4
                }
            }
            _ => 0,
        }
    }
    pub fn press(&mut self, key: Press) -> Outcome {
        use Outcome::*;
        if matches!(key, Press::Back | Press::Out) {
            if matches!(self.page, Page::Confirm | Page::Url(_)) {
                self.show(Page::Menu);
                self.benchmark_after_download = false;
                return Stay;
            }
            return Close;
        }
        if let Page::Url(s) = &mut self.page {
            match key {
                Press::Enter => return Save(s.clone()),
                Press::Remove => s.clear(),
                Press::Erase => {
                    s.pop();
                }
                _ => {}
            }
            return Stay;
        }
        let count = self.count();
        if count == 0 || self.cursor.press(key, count) || key != Press::Enter {
            return Stay;
        }
        let at = self.cursor.at;
        if self.page == Page::Confirm {
            if at == 1 {
                return Download;
            }
            self.show(Page::Menu);
            self.benchmark_after_download = false;
            return Stay;
        }
        match at {
            0 if self.enabled => Set(false),
            0 | 1 if !self.installed => {
                self.benchmark_after_download = at == 1;
                self.show(Page::Confirm);
                Stay
            }
            0 => self.enable(),
            1 => Run,
            2 => Next,
            3 => {
                self.show(Page::Url(self.url.clone()));
                Stay
            }
            4 | 5 => Play(at == 5),
            _ => Stop,
        }
    }
    fn enable(&self) -> Outcome {
        if self.too_slow {
            Outcome::Stay
        } else {
            Outcome::Set(true)
        }
    }
    pub fn installation_finished(&mut self, installed: bool) -> Outcome {
        let downloaded = matches!(self.page, Page::Download(_));
        let benchmark = std::mem::take(&mut self.benchmark_after_download);
        self.installed = installed;
        self.show(Page::Menu);
        if !installed && self.enabled {
            Outcome::Set(false)
        } else if downloaded && installed {
            if benchmark {
                Outcome::Run
            } else {
                self.enable()
            }
        } else {
            Outcome::Stay
        }
    }
    pub fn remember(&mut self, speed: f64, load: f64) {
        self.result = Some(format!(
            "Benchmark · {speed:.2}×  ·  {} {load:.2} s",
            tr("Start")
        ));
        self.too_slow = speed < 1.;
    }
    pub fn finished(&mut self, speed: f64, load: f64) -> Outcome {
        self.show(Page::Menu);
        self.remember(speed, load);
        self.has_sample = true;
        self.cursor.at = 4;
        if self.too_slow {
            Outcome::Set(false)
        } else {
            Outcome::Stay
        }
    }
    pub fn view(&self) -> View {
        let mut v = View {
            title: format!("{} · HTDemucs", tr("Vocal separation")),
            ..Default::default()
        };
        match &self.page {
            Page::Checking => v.empty = tr("Loading…").into(),
            Page::Download(p) => {
                v.empty = format!("{} {p} %", tr("Loading…"));
                v.progress = Some(*p);
            }
            Page::Benchmark { percent, seconds } => {
                v.note = self.song.clone();
                v.empty = if *percent == 0 {
                    format!("Benchmark · {} · {seconds} s", tr("Loading…"))
                } else {
                    format!("Benchmark · {percent} % · {seconds} s")
                };
                v.progress = Some(*percent);
            }
            Page::Url(s) => {
                v.field = Some(s.clone());
                v.note = tr("HTTPS URL · Del resets to the default").into();
                v = v.button("Enter", tr("Save"), Press::Enter).button(
                    "Del",
                    tr("Reset"),
                    Press::Remove,
                );
            }
            Page::Confirm => {
                v.note=tr("Download 84 MB? Local processing can use 3 GB of RAM. Songs stay on this device.").into();
                v.alert = true;
                v.title = format!(
                    "HTDemucs · {}",
                    self.url.split('/').nth(2).unwrap_or_default()
                );
                v = v.rows(&self.cursor, 2, |i| Line {
                    text: tr(if i == 0 {
                        "Cancel"
                    } else if self.benchmark_after_download {
                        "Download and test"
                    } else {
                        "Download and enable"
                    })
                    .into(),
                    ..Default::default()
                });
            }
            Page::Menu => {
                v.note = self.result.clone().unwrap_or_else(|| {
                    tr("Download HTDemucs, benchmark and listen to a sample.").into()
                });
                v = v.rows(&self.cursor, self.count(), |i| {
                    let (name, detail) = match i {
                        0 => (
                            "Vocal separation",
                            tr(if self.enabled { "On" } else { "Off" }),
                        ),
                        1 => (
                            "Benchmark",
                            if self.installed { "HTDemucs" } else { "84 MB" },
                        ),
                        2 => ("Song", self.song.as_str()),
                        3 => (
                            "Download URL",
                            self.url.split('/').nth(2).unwrap_or_default(),
                        ),
                        4 => (
                            "Play original",
                            if self.playing == Some(false) {
                                tr("Play")
                            } else {
                                ""
                            },
                        ),
                        5 => (
                            "Play instrumental",
                            if self.playing == Some(true) {
                                tr("Play")
                            } else {
                                ""
                            },
                        ),
                        _ => ("Stop", ""),
                    };
                    Line {
                        text: if i == 1 { name } else { tr(name) }.into(),
                        detail: detail.into(),
                        ..Default::default()
                    }
                });
            }
        }
        let warning = (self.page == Page::Menu && self.too_slow)
            .then_some("Too slow for real time. Separation stays off.");
        if let Some(msg) = self.notice.or(warning) {
            v.alert = true;
            v.note = if let Some(speed) = &self.result {
                format!("{speed} · {}", tr(msg))
            } else {
                tr(msg).into()
            };
        }
        if v.count > 0 {
            v = v.button("Enter", tr("Select"), Press::Enter)
        }
        v.button("Esc", tr("Back"), Press::Back)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn benchmark_shows_elapsed_loading_and_measured_progress() {
        let mut p = DemucsPanel::default();
        p.show(Page::Benchmark {
            percent: 0,
            seconds: 4,
        });
        assert!(p.view().empty.contains("4 s"));
        p.page = Page::Benchmark {
            percent: 67,
            seconds: 11,
        };
        assert_eq!(p.view().progress, Some(67));
        assert!(p.view().empty.contains("67 %"));
        assert!(!p.go(4));
    }
    #[test]
    fn preview_actions_take_one_click_and_confirmation_keeps_its_guard() {
        let mut p = DemucsPanel::default();
        p.show(Page::Confirm);
        assert!(!p.go(1));
        p.finished(2., 1.);
        for (row, want) in [
            (5, Outcome::Play(true)),
            (4, Outcome::Play(false)),
            (6, Outcome::Stop),
        ] {
            assert!(p.go(row));
            assert_eq!(p.press(Press::Enter), want);
        }
    }

    #[test]
    fn no_download_on_enter_or_cancel() {
        let mut p = DemucsPanel::default();
        p.show(Page::Menu);
        assert_eq!(p.press(Press::Enter), Outcome::Stay);
        assert_eq!(p.page, Page::Confirm);
        assert_eq!(p.press(Press::Enter), Outcome::Stay);
        assert_eq!(p.page, Page::Menu);
        p.press(Press::Enter);
        p.press(Press::Down);
        assert_eq!(p.press(Press::Enter), Outcome::Download);
        assert!(!p.enabled);
        assert_eq!(p.finished(0.9, 1.), Outcome::Set(false));
        assert!(p.view().alert);
        assert_eq!(p.press(Press::Enter), Outcome::Play(false));
        p.press(Press::Down);
        assert_eq!(p.press(Press::Enter), Outcome::Play(true));
        assert_eq!(p.finished(2., 2.), Outcome::Stay);
    }

    #[test]
    fn only_the_benchmark_row_starts_a_test_even_after_download() {
        for (row, expected) in [(0, Outcome::Set(true)), (1, Outcome::Run)] {
            let mut p = DemucsPanel::default();
            assert_eq!(p.installation_finished(false), Outcome::Stay);
            p.go(row);
            assert_eq!(p.press(Press::Enter), Outcome::Stay);
            assert_eq!(p.page, Page::Confirm);
            p.go(1);
            assert_eq!(p.press(Press::Enter), Outcome::Download);
            p.show(Page::Download(100));
            assert_eq!(p.installation_finished(true), expected);
            p.go(row);
            assert_eq!(p.press(Press::Enter), expected);
        }
    }

    #[test]
    fn restored_result_has_no_stale_preview_and_keeps_slow_warning() {
        let mut p = DemucsPanel::default();
        p.remember(0.75, 1.5);
        assert_eq!(p.installation_finished(true), Outcome::Stay);
        assert!(p.view().note.contains("0.75×"));
        assert!(p.view().alert);
        assert_eq!(p.count(), 4);
        assert_eq!(p.press(Press::Enter), Outcome::Stay);
        p.go(1);
        assert_eq!(p.press(Press::Enter), Outcome::Run);
        assert_eq!(p.finished(1.75, 1.25), Outcome::Stay);
        assert!(!p.view().alert);
        assert_eq!(p.count(), 7);
        p.go(0);
        assert_eq!(p.press(Press::Enter), Outcome::Set(true));
    }
}
