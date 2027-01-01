//! The pages of the results: the points, the best results of the song, and in a
//! medley every single song.

use super::*;
use rsing_library::stats::{worker::Read, TopList};
use rsing_ui::performance::Review;
use rsing_ui::results_motion::ResultsMotion;
use rsing_ui::ResultRow;

/// One song of a medley, as its results stood at the end of the excerpt.
pub(super) struct SongPage {
    pub label: String,
    pub rows: Vec<ResultRow>,
    pub review: Review,
    /// Shown at once; the show belongs to the first page.
    pub motion: ResultsMotion,
}

impl SongPage {
    pub fn new(label: String, rows: Vec<ResultRow>) -> Self {
        let parts: Vec<_> = rows.iter().map(ResultRow::counted_parts).collect();
        let mut motion = ResultsMotion::open(&parts);
        motion.settle();
        Self {
            label,
            review: Review::new(&rows),
            rows,
            motion,
        }
    }
}

#[derive(Default)]
pub(super) struct Pages {
    /// 0 is the page with the points.
    pub page: usize,
    pub songs: Vec<SongPage>,
    /// The best results of the song, once the statistics have answered.
    pub top: Vec<TopList>,
    top_seen: bool,
    /// The round whose best results are shown.
    attempt: Option<String>,
    request: u64,
}

impl Pages {
    /// The results are left; a late answer belongs to nobody.
    pub fn close(&mut self) {
        let request = self.request + 1;
        *self = Self {
            request,
            ..Self::default()
        };
    }

    pub fn count(&self) -> usize {
        let songs = match self.songs.len() {
            // The average of one song is that song.
            1 => 0,
            songs => songs,
        };
        1 + songs + usize::from(!self.top.is_empty())
    }

    /// The song of a medley that is shown.
    pub fn song(&self) -> Option<&SongPage> {
        self.songs.get(self.page.checked_sub(1)?)
    }

    /// The best results are shown.
    pub fn on_top(&self) -> bool {
        !self.top.is_empty() && self.page + 1 == self.count()
    }

    fn turn(&mut self, pages: i32) {
        let last = self.count() as i64 - 1;
        self.page = (self.page as i64 + i64::from(pages)).clamp(0, last) as usize;
        self.top_seen |= self.on_top();
    }

    /// Whoever wants the list sees it once before the results are left.
    pub fn top_pending(&self) -> bool {
        !self.top.is_empty() && !self.top_seen
    }

    fn show_top_once(&mut self) -> bool {
        if !self.top_pending() {
            return false;
        }
        self.page = self.count() - 1;
        self.top_seen = true;
        true
    }

    pub fn accepts(&self, id: u64) -> bool {
        id == self.request && self.attempt.is_some()
    }

    fn accept(&mut self, id: u64, lists: Vec<TopList>) {
        if self.accepts(id) {
            self.top = lists.into_iter().filter(|l| !l.rows.is_empty()).collect();
            self.page = self.page.min(self.count() - 1);
        }
    }
}

impl App {
    /// Look up the best results of the song of this round.
    pub(super) fn request_top_list(&mut self, attempt: &str) {
        self.results_screen.pages.attempt = Some(attempt.to_string());
        self.refresh_top_list();
    }

    /// Reading may overtake writing, so ask again as soon as the round is saved.
    pub(super) fn refresh_top_list(&mut self) {
        let pages = &mut self.results_screen.pages;
        if let (Some(attempt), Some(worker)) = (&pages.attempt, &mut self.statistics.worker) {
            pages.request += 1;
            // A short round can finish before its start has reached the database.
            // In that case even the lookup of previous records needs a retry.
            if self.statistics.song_records.is_empty() {
                worker.read(pages.request, Read::Records(attempt.clone()));
            }
            worker.read(pages.request, Read::Top(attempt.clone()));
        }
    }

    pub(super) fn accept_top_list(&mut self, id: u64, lists: Result<Vec<TopList>, String>) {
        match lists {
            Ok(lists) => self.results_screen.pages.accept(id, lists),
            Err(error) => eprintln!("[rsing] statistics: {error}"),
        }
    }

    pub(super) fn turn_results(&mut self, pages: i32) {
        self.results_screen.pages.turn(pages);
        self.pointer.cancel();
        self.hit_screen = None;
    }

    /// Instead of leaving the results the best ones of the song come first, if
    /// the player has set it so.
    pub(super) fn top_list_first(&mut self) -> bool {
        self.settings.top_list && self.results_screen.pages.show_top_once()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::stats::TopRow;

    fn list(name: &str) -> TopList {
        TopList {
            part: 0,
            difficulty: "medium".into(),
            rows: vec![TopRow {
                place: 1,
                name: name.into(),
                score: 5000,
                date: 0,
                part: 0,
                new: true,
            }],
        }
    }

    #[test]
    fn the_best_results_are_the_last_page_and_come_once_before_leaving() {
        let mut pages = Pages {
            attempt: Some("round".into()),
            ..Default::default()
        };
        assert_eq!(pages.count(), 1);
        assert!(!pages.show_top_once());
        pages.accept(7, vec![list("Late")]);
        assert_eq!(pages.count(), 1, "the answer to another question");
        pages.accept(0, vec![list("Ada")]);
        assert_eq!(pages.count(), 2);
        assert!(!pages.on_top());
        assert!(pages.show_top_once());
        assert!(pages.on_top());
        assert!(!pages.show_top_once());
        pages.close();
        assert_eq!((pages.count(), pages.page), (1, 0));
        pages.accept(0, vec![list("Ada")]);
        assert_eq!(pages.count(), 1);
    }

    #[test]
    fn who_has_seen_the_list_already_does_not_see_it_again() {
        let mut pages = Pages {
            top: vec![list("Ada")],
            ..Default::default()
        };
        pages.turn(1);
        pages.turn(-1);
        assert_eq!(pages.page, 0);
        assert!(!pages.show_top_once());
    }

    #[test]
    fn a_medley_has_a_page_for_every_song_unless_there_is_only_one() {
        let song = |n: &str| SongPage::new(n.into(), Vec::new());
        let mut pages = Pages {
            songs: vec![song("One")],
            ..Default::default()
        };
        assert_eq!(pages.count(), 1);
        pages.songs.push(song("Two"));
        assert_eq!(pages.count(), 3);
        assert!(pages.song().is_none());
        pages.turn(9);
        assert_eq!(pages.page, 2);
        assert_eq!(pages.song().unwrap().label, "Two");
        assert!(!pages.on_top());
        pages.turn(-1);
        assert_eq!(pages.song().unwrap().label, "One");
    }
}
