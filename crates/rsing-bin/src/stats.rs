//! Statistics worker ownership, profiles and UI dispatch.
use super::*;
use rsing_library::stats::{
    self as data,
    worker::{Read, Reply, Worker, Write},
    Person,
};
use rsing_library::ContestKind;
use rsing_render::{TEXT, TEXT_DIM};
use rsing_ui::ProfileTarget;
#[derive(Default)]
pub(super) struct Statistics {
    pub worker: Option<Worker>,
    pub ui: rsing_ui::stats::StatsState,
    pub roster: Vec<Person>,
    pub contest: Option<contest_record::RecordedContest>,
    /// For whom the page of the profiles is open.
    pub profile_target: Option<ProfileTarget>,
    pub profiles: Vec<Person>,
    pub profile_search: String,
    pub profile_name: String,
    pub profile_creating: bool,
    pub profile_deleting: bool,
    pub profile_delete_target: Option<Person>,
    pub profile_pending_delete: Option<String>,
    pub profile_has_next: bool,
    /// The name of the target, as the page shows it.
    pub profile_label: String,
    pub profile_page: usize,
    pub profile_cursor: usize,
    pub profile_generation: u64,
    pub profile_loading: bool,
    /// Catalog text, translated when it is drawn.
    pub profile_error: Option<&'static str>,
    pub suspended: bool,
    pub notice: Option<&'static str>,
    pub closing: Option<std::time::Instant>,
    /// When the last result was saved: this is news for a moment only.
    saved_at: Option<std::time::Instant>,
    /// Something waits that somebody has done, not only the game itself.
    unsaved_news: bool,
    /// Best score of the song before the round on the results screen.
    pub song_records: Vec<Option<i64>>,
    song_records_request: u64,
    holder_request: u64,
    /// Plays and best results of every song, for the song selection.
    pub songs: Option<data::SongHistory>,
    songs_request: u64,
    songs_profile: Option<String>,
    /// The song whose best singers are wanted, and these once they are known.
    leaders_wish: Option<(String, usize)>,
    leaders: Option<data::Leaders>,
    leaders_request: u64,
    ranking_request: u64,
    erasable_request: u64,
    /// Results from UltraStar.
    pub imported: data::ultrastar::Imported,
    /// Who a name of UltraStar can be, once it was asked.
    pub singers: Option<data::ultrastar::Singers>,
    ultrastar_request: u64,
}
const RESULT_REJECTED: &str = "A result could not be saved.";
const PAUSED: &str = "Recording paused · F5: retry";
/// Somebody is in the setup twice.
/// The question of Open Mic for the profiles. All others count from 0.
const OPEN_MIC: u64 = u64::MAX;
pub(super) const TWICE: &str = "This player is already in the roster.";
/// How long the screen says that the results are saved.
const SAVED_FOR: std::time::Duration = std::time::Duration::from_secs(4);
const UNAVAILABLE: &str = "Statistics unavailable. Retry saving.";
pub(super) const SETTINGS_RESET: &str = "Damaged settings were reset. A backup was kept.";
#[derive(Clone)]
pub(super) struct Recording {
    pub id: String,
    pub changed: bool,
    pub initial: Vec<rsing_scoring::Difficulty>,
}
impl Statistics {
    /// Results could not be saved, and somebody has to say what happens now.
    pub fn asks(&self) -> bool {
        let failed = self.worker.as_ref().is_some_and(|w| w.error.is_some());
        failed && !self.suspended
    }
    pub fn status(&self) -> &'static str {
        if let Some(notice) = self.notice {
            return notice;
        }
        if self.suspended {
            return PAUSED;
        }
        match &self.worker {
            Some(w) if w.error.is_some() => "F5: retry saving · F6: continue without recording",
            Some(w) if !w.saved() => "Saving statistics…",
            Some(_) if self.saved_at.is_some_and(|at| at.elapsed() < SAVED_FOR) => {
                "Statistics saved"
            }
            _ => "",
        }
    }
    /// Forget the last song's records and look up the ones of this round.
    pub fn request_records(&mut self, recording: &Recording) {
        self.song_records_request += 1;
        self.song_records.clear();
        if let Some(worker) = &mut self.worker {
            worker.read(
                self.song_records_request,
                Read::Records(recording.id.clone()),
            );
        }
    }
    /// Look up who holds the records of a song that is about to start: one per
    /// singer, by the own part (0 in a solo song) and level. An older answer
    /// never belongs to this song, so call this even without a question.
    pub fn request_holders(&mut self, song: &rsing_format::Song, singers: Vec<(u8, String)>) {
        self.holder_request += 1;
        if singers.is_empty() {
            return;
        }
        if let (Some(worker), Ok(song)) = (&mut self.worker, data::fingerprint(song)) {
            let read = Read::Holders { song, of: singers };
            worker.read(self.holder_request, read);
        }
    }

    /// Ask for all profiles, which the guests of Open Mic can get.
    pub fn ask_open_profiles(&mut self) {
        if let Some(worker) = &mut self.worker {
            worker.read(OPEN_MIC, Read::Singers);
        }
    }

    /// Ask for the history of all songs, with the best results of `profile`.
    pub fn request_songs(&mut self, profile: Option<String>) {
        self.songs_request += 1;
        self.songs_profile = profile;
        if let Some(worker) = &mut self.worker {
            worker.read(self.songs_request, Read::Songs(self.songs_profile.clone()));
        }
    }
    /// Look up the best singers of a song. The same question again costs nothing.
    pub fn request_leaders(&mut self, song: &str, count: usize) {
        let wish = (song.to_string(), count);
        if self.leaders_wish.as_ref() == Some(&wish) {
            return;
        }
        self.forget_leaders();
        self.leaders_wish = Some(wish);
        if let Some(worker) = &mut self.worker {
            let read = Read::Leaders {
                song: song.into(),
                count,
            };
            worker.read(self.leaders_request, read);
        }
    }

    /// Look up everybody who sang a song.
    pub fn request_ranking(&mut self, song: &str) {
        self.ranking_request += 1;
        if let Some(worker) = &mut self.worker {
            worker.read(self.ranking_request, Read::Ranking(song.into()));
        }
    }

    /// Look up what can be deleted from a row. Returns whether there is an answer.
    pub fn request_erasable(&mut self, about: data::Subject) -> bool {
        self.erasable_request += 1;
        let Some(worker) = &mut self.worker else {
            return false;
        };
        worker.read(self.erasable_request, Read::Erasable(about));
        true
    }

    /// New results may have come, or the answer is not wanted any more.
    pub fn forget_leaders(&mut self) {
        self.leaders_request += 1;
        self.leaders_wish = None;
        self.leaders = None;
    }

    /// The best results of this song at the difficulty of the first singer.
    pub fn leaders_of(
        &self,
        song: Option<&rsing_library::SongIndexEntry>,
        settings: &rsing_library::Settings,
    ) -> &[data::BestResult] {
        let asked = self.leaders_wish.as_ref();
        let known = song.is_some_and(|song| asked.is_some_and(|(key, _)| *key == song.facts.key));
        let leaders = self.leaders.as_ref().filter(|_| known);
        leaders.map_or(&[], |leaders| &leaders[song_select::level(settings)])
    }

    /// Something about the results of UltraStar.
    pub fn ask_ultrastar(&mut self, read: Read) {
        self.ultrastar_request += 1;
        if matches!(read, Read::Singers) {
            self.singers = None;
        }
        if let Some(worker) = &mut self.worker {
            worker.read(self.ultrastar_request, read);
        }
    }

    /// Players read a general text; the cause goes to the terminal.
    fn profile_failed(&mut self, cause: &str) {
        eprintln!("[rsing] statistics: {cause}");
        self.profile_error = Some(UNAVAILABLE);
    }
    pub fn write(&mut self, command: Write) {
        self.unsaved_news |= !matches!(command, Write::SavedStates { .. });
        if let Some(worker) = &mut self.worker {
            // Every gameplay start reserves enough room for its terminal write.
            if let Err(e) = worker.enqueue(command) {
                worker.error = Some(e);
            }
        }
    }
    pub fn can_start(&mut self) -> bool {
        let ready = self.suspended || self.worker.as_ref().is_none_or(Worker::can_start);
        self.notice = (!ready).then_some("F5: retry saving · F6: continue without recording");
        ready
    }
    /// The page of the profiles is open for the filter. Nobody gets a new profile there.
    fn filters(&self) -> bool {
        self.profile_target == Some(ProfileTarget::Filter)
    }
}
impl App {
    pub(super) fn poll_statistics(&mut self) {
        let stats = &mut self.statistics;
        let replies = stats.worker.as_mut().map(|worker| {
            let waited = worker.pending() > 0;
            let replies = worker.poll();
            if waited && worker.saved() && std::mem::take(&mut stats.unsaved_news) {
                stats.saved_at = Some(std::time::Instant::now());
            }
            replies
        });
        let replies = replies.unwrap_or_default();
        let (mut refresh, mut refresh_page) = (false, false);
        for reply in replies {
            match reply {
                Reply::Page(id, page) => {
                    if let Err(e) = &page {
                        eprintln!("[rsing] statistics: {e}");
                    }
                    // More rows of the same list leave everything in its place.
                    let follows = self.statistics.ui.follows();
                    if self.statistics.ui.accept(id, page) && !follows {
                        self.pointer.cancel();
                        self.hit_screen = None;
                    }
                    refresh_page |= self.statistics.ui.leave_empty();
                }
                Reply::Erasable(id, found) if id == self.statistics.erasable_request => {
                    self.show_erasable(found);
                }
                Reply::Erased(erased) => {
                    self.statistics.ui.erased |= erased.is_ok();
                    self.results_erased(erased);
                }
                Reply::Profiles(id, result) if id == self.statistics.profile_generation => {
                    self.pointer.cancel();
                    self.hit_screen = None;
                    self.statistics.profile_loading = false;
                    match result {
                        Ok(mut profiles) => {
                            self.statistics.profile_has_next =
                                profiles.len() > data::PROFILE_PAGE_SIZE;
                            profiles.truncate(data::PROFILE_PAGE_SIZE);
                            self.statistics.profiles = profiles;
                            self.statistics.profile_error = None;
                        }
                        Err(e) => self.statistics.profile_failed(&e),
                    }
                    if !self
                        .profile_actions()
                        .contains(&self.statistics.profile_cursor)
                    {
                        self.statistics.profile_cursor = self.profile_actions()[0];
                    }
                }
                Reply::Records(id, result) if id == self.statistics.song_records_request => {
                    self.statistics.song_records = result.unwrap_or_default();
                }
                Reply::Holders(id, result) if id == self.statistics.holder_request => {
                    let record = |(score, holder)| rsing_ui::show::SongRecord { score, holder };
                    let records = result.unwrap_or_default().into_iter();
                    let records: Vec<_> = records.map(|holder| holder.map(record)).collect();
                    match &mut self.screen {
                        // Known late; it stands for the level of the start.
                        Screen::Gameplay(session) => {
                            if !session.recording.as_ref().is_some_and(|r| r.changed) {
                                session.show.set_records(records);
                            }
                        }
                        Screen::None => self.counting.records = records,
                    }
                }
                Reply::Songs(id, songs) if id == self.statistics.songs_request => {
                    self.songs_answered(songs);
                }
                Reply::Averages(id, Ok(averages)) => self.accept_averages(id, averages),
                Reply::Leaders(id, result) if id == self.statistics.leaders_request => {
                    self.statistics.leaders = result.ok();
                }
                Reply::Ranking(id, ranking) if id == self.statistics.ranking_request => {
                    self.show_ranking(ranking);
                }
                Reply::DeletedProfiles(ids) => {
                    self.clear_deleted_selections(&ids);
                    self.make_guests(&ids);
                    if self
                        .statistics
                        .profile_pending_delete
                        .as_ref()
                        .is_some_and(|id| ids.contains(id))
                    {
                        self.statistics.profile_pending_delete = None;
                        self.statistics.profile_delete_target = None;
                        self.statistics.profile_cursor = 0;
                        self.statistics.profile_page = 0;
                        if self.game.state == AppState::Profiles {
                            self.refresh_profiles();
                        }
                    }
                }
                Reply::Top(id, lists) => self.accept_top_list(id, lists),
                Reply::Imported(_, Ok(imported)) => {
                    self.statistics.imported = imported;
                    if self.statistics.ui.set_imported(imported.all > 0) {
                        self.refresh_stats();
                    }
                    if self.statistics.worker.as_ref().is_some_and(Worker::saved) {
                        self.ultrastar_done(None);
                    }
                }
                Reply::Singers(id, singers) if id == self.statistics.ultrastar_request => {
                    self.statistics.singers = Some(singers.unwrap_or_default());
                    self.show_ultrastar();
                }
                Reply::Singers(OPEN_MIC, Ok(singers)) => self.offer_profiles(singers.profiles),
                Reply::Exported(_, result) => match result {
                    Ok((path, results)) => self.ultrastar_exported(&path, results),
                    Err(e) => {
                        eprintln!("[rsing] export for UltraStar: {e}");
                        let text = tr("The results could not be written.").into();
                        self.ultrastar_done(Some(text));
                    }
                },
                Reply::Saved => {
                    self.statistics.notice = None;
                    self.refresh_top_list();
                    refresh = true;
                }
                Reply::Ready => {
                    self.report_saved_states();
                    // The database opens right after the start-up notice.
                    self.statistics
                        .notice
                        .take_if(|notice| *notice != SETTINGS_RESET);
                    refresh = true;
                }
                Reply::Rejected(e) => {
                    self.statistics.notice = Some(RESULT_REJECTED);
                    eprintln!("[rsing] statistics record dropped: {e}");
                    refresh = true;
                }
                Reply::ContestRefused(e) => {
                    eprintln!("[rsing] a contest did not get its round: {e}");
                }
                Reply::Error(e) => {
                    if self.statistics.profile_pending_delete.is_some() {
                        self.statistics.profile_failed(&e);
                    } else {
                        eprintln!("[rsing] statistics: {e}");
                        self.ultrastar_failed();
                    }
                }
                _ => {}
            }
        }
        if refresh {
            // Results arrive here long before the song list is open again.
            let profile = self.statistics.songs_profile.clone();
            self.statistics.request_songs(profile);
            self.statistics.forget_leaders();
            self.request_averages();
            if self.open_mic.page.running {
                self.statistics.ask_open_profiles();
            }
            if let Some(worker) = &mut self.statistics.worker {
                worker.read(0, Read::Imported);
            }
        }
        if (refresh || refresh_page) && self.game.state == AppState::Stats {
            self.refresh_stats();
        }
        if let Some(since) = self.statistics.closing {
            if self
                .statistics
                .worker
                .as_ref()
                .is_none_or(|w| w.pending() == 0)
            {
                self.quit_requested = true;
            } else if since.elapsed().as_secs() >= 3 {
                self.statistics.closing = None;
                self.statistics.notice =
                    Some("Results are not saved. Retry or press Q to quit without saving.");
                self.game.state = AppState::Stats;
                self.refresh_stats();
            }
        }
    }
    fn clear_deleted_selections(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        for players in [
            &mut self.player_select,
            &mut self.challenge_setup.players,
            &mut self.contest.setup.players,
        ] {
            for (i, id) in players.profile_ids.iter_mut().enumerate() {
                if id.as_ref().is_some_and(|id| ids.contains(id)) {
                    *id = None;
                    if let Some(name) = players.names.get_mut(i) {
                        name.clear();
                    }
                }
            }
        }
        for (names, profiles) in [
            (
                &mut self.settings.player_names,
                &mut self.settings.player_ids,
            ),
            (
                &mut self.settings.challenge_player_names,
                &mut self.settings.challenge_player_ids,
            ),
            (
                &mut self.settings.party_player_names,
                &mut self.settings.party_player_ids,
            ),
        ] {
            for (i, id) in profiles.iter_mut().enumerate() {
                if id.as_ref().is_some_and(|id| ids.contains(id)) {
                    *id = None;
                    if let Some(name) = names.get_mut(i) {
                        name.clear();
                    }
                }
            }
        }
        self.save_settings();
    }
    /// The last chance to keep what belongs to this evening. The system ends
    /// the program right after it, so wait for the disk, but not forever.
    pub(super) fn finish_before_exit(&mut self) {
        self.request_statistics_quit();
        let started = std::time::Instant::now();
        while !self.quit_requested && started.elapsed() < std::time::Duration::from_secs(2) {
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.poll_statistics();
            let pending = self.statistics.worker.as_ref().map_or(0, Worker::pending);
            self.quit_requested |= pending == 0;
        }
        self.saved_states
            .keeper
            .wait(std::time::Duration::from_secs(2));
        super::voice_recording::wait_for_files(std::time::Duration::from_secs(2));
    }

    pub(super) fn request_statistics_quit(&mut self) {
        self.finish_editor();
        if self.statistics.closing.is_some() {
            return;
        }
        if self.game.state == AppState::SongSelect {
            self.remember_song();
        }
        self.close_pitch_test();
        if matches!(self.screen, Screen::Gameplay(_)) {
            self.leave_song();
            self.stop_results_media();
            self.forget_song_settings();
        }
        self.record_contest_end();
        if self
            .statistics
            .worker
            .as_ref()
            .is_none_or(|w| w.pending() == 0)
        {
            self.quit_requested = true;
        } else {
            self.statistics.closing = Some(std::time::Instant::now());
        }
    }
    pub(super) fn refresh_stats(&mut self) {
        let (id, q) = self.statistics.ui.refresh();
        self.read_stats(id, q);
    }
    /// Read the next rows before the list gets to them.
    pub(super) fn follow_stats(&mut self) {
        if self.game.state != AppState::Stats {
            return;
        }
        if let Some((id, q)) = self.statistics.ui.follow() {
            self.read_stats(id, q);
        }
    }
    fn read_stats(&mut self, id: u64, q: data::Query) {
        if q.view.of_library() {
            return self.show_library_page(id, &q);
        }
        if let Some(w) = &mut self.statistics.worker {
            w.read(id, Read::Page(Box::new(q)));
        } else {
            self.statistics.ui.accept(id, Ok(Default::default()));
        }
    }
    /// A page about the songs of the library. What was sung comes from the history
    /// of the song selection; until it is known the page keeps loading.
    fn show_library_page(&mut self, id: u64, q: &data::Query) {
        let unread = self.library_reading.is_some();
        let songs = &self.game.library;
        let page = match &self.statistics.songs {
            Some(_) if unread => return,
            Some(history) => data::library_page(songs, history, q),
            None if self.statistics.worker.is_none() => {
                data::library_page(songs, &Default::default(), q)
            }
            None if self
                .statistics
                .worker
                .as_ref()
                .is_some_and(|w| w.error.is_some()) =>
            {
                let unavailable = Err(UNAVAILABLE.to_string());
                self.statistics.ui.accept(id, unavailable);
                return;
            }
            None => {
                let profile = self.statistics.songs_profile.clone();
                return self.statistics.request_songs(profile);
            }
        };
        self.statistics.ui.accept(id, Ok(page));
    }
    fn songs_answered(&mut self, songs: Result<data::SongHistory, String>) {
        match songs {
            Ok(songs) => {
                self.statistics.songs = Some(songs);
                self.refresh_library_page();
            }
            // After a failed read the last answer is still the best one. Only a
            // page that waits for the first one has to hear of it.
            Err(e) => {
                eprintln!("[rsing] statistics: {e}");
                let ui = &mut self.statistics.ui;
                if self.statistics.songs.is_none() && ui.query.view.of_library() {
                    ui.accept(ui.generation, Err(UNAVAILABLE.to_string()));
                }
            }
        }
    }
    /// The library or the history has arrived.
    pub(super) fn refresh_library_page(&mut self) {
        if self.game.state == AppState::Stats && self.statistics.ui.query.view.of_library() {
            self.refresh_stats();
        }
    }
    pub(super) fn open_stats(&mut self) {
        self.game.state = AppState::Stats;
        self.refresh_stats();
    }
    pub(super) fn stats_action(&mut self, action: usize, value: i32) {
        let ui = &mut self.statistics.ui;
        ui.adjusting = false;
        if ui.controls().iter().any(|c| c.0 == action) {
            ui.focus = action;
        }
        match action {
            0 => ui.tab(value as usize),
            1 | 2 => {
                ui.focus = action;
                return;
            }
            3..=6 => {
                ui.focus = action;
                ui.cycle(value);
            }
            7 => {
                ui.selected = value as usize;
                ui.focus = 7;
                if !ui.open() {
                    return;
                }
            }
            8 => {
                ui.query.reverse = !ui.query.reverse;
                ui.rewind();
            }
            9 => ui.contests(),
            10 => {
                ui.query.status = match ui.query.status {
                    None => Some(data::ContestStatus::Completed),
                    Some(_) => None,
                };
                ui.rewind();
            }
            11 => {
                self.statistics.suspended = false;
                self.statistics.notice = None;
                if let Some(w) = &mut self.statistics.worker {
                    w.retry();
                }
            }
            14 => {
                ui.filters_open = !ui.filters_open;
                ui.focus = 14;
                return;
            }
            15 => ui.reset_filters(),
            16 => {
                self.open_profiles();
                return;
            }
            19 => {
                ui.query.view = if ui.query.view == data::View::PlayerScores {
                    data::View::History
                } else {
                    data::View::PlayerScores
                };
                ui.rewind();
                ui.query.sort_column = None;
                ui.query.reverse = false;
                ui.focus = 19;
            }
            20 => ui.show(data::View::Songs),
            21 => ui.show(data::View::Players),
            22 => ui.show(data::View::Highscores),
            23 => ui.show(data::View::History),
            25 => ui.show(data::View::Averages),
            13 => {
                ui.focus = 13;
                ui.sort_focus = value as usize;
                if ui.query.sort_column == Some(value as usize) {
                    ui.query.reverse = !ui.query.reverse;
                } else {
                    ui.query.sort_column = Some(value as usize);
                    ui.query.reverse = false;
                }
                ui.rewind();
            }
            rsing_ui::stats::ERASE => return self.open_erase(),
            rsing_ui::stats::ULTRASTAR => return self.open_ultrastar(),
            rsing_ui::stats::BACK => {
                ui.back();
            }
            _ => return,
        }
        self.refresh_stats();
    }
    pub(super) fn stats_key(&mut self, key: KeyCode, typed: Option<char>) {
        if key == KeyCode::KeyQ
            && self.statistics.notice
                == Some("Results are not saved. Retry or press Q to quit without saving.")
        {
            self.quit_requested = true;
            return;
        }
        if self.statistics.ui.adjusting {
            match key {
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape => {
                    self.statistics.ui.adjusting = false
                }
                KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                    self.statistics
                        .ui
                        .cycle(if key == KeyCode::ArrowLeft { -1 } else { 1 });
                    self.refresh_stats();
                }
                _ => {}
            }
            return;
        }
        match key {
            KeyCode::Escape => {
                if !self.statistics.ui.back() {
                    self.game.state = AppState::MainMenu;
                    return;
                }
            }
            KeyCode::Tab => {
                self.statistics
                    .ui
                    .focus_next(if self.modifiers.shift_key() { -1 } else { 1 });
                return;
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                let d = if key == KeyCode::ArrowLeft { -1 } else { 1 };
                if self.statistics.ui.focus == 13 {
                    let ui = &mut self.statistics.ui;
                    ui.sort_focus = (ui.sort_focus as i32 + d)
                        .clamp(0, ui.page.headers.len().saturating_sub(1) as i32)
                        as usize;
                    return;
                }
                self.statistics.ui.navigate(if d < 0 {
                    rsing_ui::navigation::Direction::Left
                } else {
                    rsing_ui::navigation::Direction::Right
                });
                return;
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let changed = self.statistics.ui.navigate(if key == KeyCode::ArrowUp {
                    rsing_ui::navigation::Direction::Up
                } else {
                    rsing_ui::navigation::Direction::Down
                });
                if !changed {
                    return;
                }
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let focus = self.statistics.ui.focus;
                if matches!(focus, 3..=6) {
                    self.statistics.ui.adjusting = true;
                    return;
                }
                if focus == 7 {
                    if !self.statistics.ui.open() {
                        return;
                    }
                } else if focus == 0 {
                    self.statistics
                        .ui
                        .navigate(rsing_ui::navigation::Direction::Right);
                    return;
                } else {
                    self.stats_action(
                        focus,
                        if focus == 13 {
                            self.statistics.ui.sort_focus as i32
                        } else {
                            1
                        },
                    );
                    return;
                }
            }
            KeyCode::PageUp | KeyCode::PageDown => {
                let pages = if key == KeyCode::PageUp { -1 } else { 1 };
                self.statistics.ui.paginate(pages);
                return;
            }
            KeyCode::Backspace => self.statistics.ui.backspace(),
            KeyCode::Delete => return self.open_erase(),
            KeyCode::F5 => {
                self.stats_action(11, 0);
                return;
            }
            _ => {
                if let Some(c) = typed {
                    self.statistics.ui.type_char(c);
                } else {
                    return;
                }
            }
        }
        self.refresh_stats();
    }
    /// The contest whose setup is open. Without one, it is the setup of Sing.
    fn open_setup(&self) -> Option<ContestKind> {
        match self.game.state {
            AppState::ChallengeSetup => Some(ContestKind::Single),
            AppState::Party => Some(ContestKind::Teams),
            _ => None,
        }
    }
    fn players_of(&mut self, setup: Option<ContestKind>) -> &mut rsing_ui::PlayerSelectState {
        match setup {
            None => &mut self.player_select,
            Some(ContestKind::Teams) => &mut self.contest.setup.players,
            Some(_) => &mut self.challenge_setup.players,
        }
    }
    /// The people in the setup that is open.
    pub(super) fn setup_players(&mut self) -> &mut rsing_ui::PlayerSelectState {
        self.players_of(self.open_setup())
    }
    /// Returns false only when the focused Start action should submit setup.
    pub(super) fn setup_navigation(&mut self, key: KeyCode) -> bool {
        let challenge = self.game.state == AppState::ChallengeSetup;
        if self.setup_players().adjusting {
            match key {
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape => {
                    self.setup_players().adjusting = false;
                    return true;
                }
                KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                    let delta = if key == KeyCode::ArrowLeft { -1 } else { 1 };
                    let p = self.setup_players();
                    if p.focus == p.num_players {
                        self.change_setup_count(delta);
                    } else {
                        self.challenge_setup.change_rounds(delta);
                    }
                    return true;
                }
                _ => {}
            }
        }
        match key {
            KeyCode::Escape => self.leave_setup(),
            KeyCode::Tab => {
                let delta = if self.modifiers.shift_key() { -1 } else { 1 };
                self.setup_players().navigate_setup(delta, true);
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                use rsing_ui::navigation::Direction;
                let direction = match key {
                    KeyCode::ArrowUp => Direction::Up,
                    KeyCode::ArrowDown => Direction::Down,
                    KeyCode::ArrowLeft => Direction::Left,
                    _ => Direction::Right,
                };
                self.setup_players().navigate_direction(direction);
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let players = self.setup_players();
                if players.focus < players.num_players {
                    self.open_profiles();
                } else if players.focus == players.num_players
                    || (challenge && players.focus == players.num_players + 1)
                {
                    players.adjusting = true;
                } else if players.focus == players.start_focus() {
                    return false;
                } else if challenge && players.focus > players.start_focus() + 1 {
                    self.open_contest_options(false);
                } else {
                    self.leave_setup();
                }
            }
            KeyCode::KeyO if challenge => self.open_contest_options(false),
            KeyCode::KeyD if !challenge => self.change_setup_difficulty(),
            _ => {}
        }
        true
    }
    /// "Sing together" has asked for the singers of a song: back to that song.
    /// Otherwise back to the page of the mode.
    fn leave_setup(&mut self) {
        let asked = self.panels.next_song.take().is_some();
        self.game.state = match self.game.state {
            AppState::PlayerSelect if asked => AppState::SongSelect,
            AppState::PlayerSelect => AppState::SingMenu,
            _ => AppState::PartyMenu,
        };
    }
    pub(super) fn change_setup_count(&mut self, delta: i32) {
        if self.game.state == AppState::ChallengeSetup {
            self.challenge_setup.change_count(delta);
        } else {
            let p = &mut self.player_select;
            p.num_players =
                (p.num_players as i32 - 1 + delta).rem_euclid(p.max_players as i32) as usize + 1;
            p.editing = p.editing.min(p.num_players - 1);
        }
        let players = self.setup_players();
        players.focus = players.num_players;
    }
    pub(super) fn open_profiles(&mut self) {
        self.statistics.ui.adjusting = false;
        let slot = self.setup_players().editing;
        let target = match (self.game.state, self.open_setup()) {
            (AppState::Stats, _) => ProfileTarget::Filter,
            (AppState::PlayerSelect, _) => ProfileTarget::Sing(slot),
            (_, Some(kind)) => ProfileTarget::Setup(kind, slot),
            _ => return,
        };
        let label = match target {
            ProfileTarget::Filter => tr("Player").to_string(),
            _ => {
                let players = self.setup_players();
                players.adjusting = false;
                players.guest(players.editing)
            }
        };
        self.choose_profile_for(target, label);
    }
    /// Open the page of the profiles. `label` tells for whom.
    pub(super) fn choose_profile_for(&mut self, target: ProfileTarget, label: String) {
        self.statistics.profile_target = Some(target);
        self.statistics.profile_label = label;
        self.statistics.profile_search.clear();
        self.statistics.profile_name.clear();
        self.statistics.profile_creating = false;
        self.statistics.profile_deleting = false;
        self.statistics.profile_delete_target = None;
        self.statistics.profile_page = 0;
        self.statistics.profile_cursor = 0;
        self.game.state = AppState::Profiles;
        self.refresh_profiles();
    }
    fn refresh_profiles(&mut self) {
        self.statistics.profile_generation += 1;
        self.statistics.profile_loading = true;
        self.statistics.profiles.clear();
        self.statistics.profile_error = None;
        self.statistics.profile_has_next = false;
        let filters = self.statistics.filters();
        if let Some(w) = &mut self.statistics.worker {
            w.read(
                self.statistics.profile_generation,
                Read::Profiles(
                    self.statistics.profile_search.clone(),
                    self.statistics.profile_page * data::PROFILE_PAGE_SIZE,
                    filters,
                ),
            );
        } else {
            self.statistics.profile_loading = false;
            self.statistics.profile_cursor = self.profile_actions()[0];
        }
    }
    fn profile_actions(&self) -> Vec<usize> {
        if self.statistics.profile_delete_target.is_some() {
            return if self.statistics.profile_pending_delete.is_some() {
                vec![54]
            } else {
                vec![59, 58]
            };
        }
        if self.statistics.profile_creating {
            return vec![56, 55, 54];
        }
        let mut actions: Vec<_> = (0..self.statistics.profiles.len()).collect();
        if !self.statistics.profile_deleting {
            if !self.statistics.filters() {
                actions.push(50);
            }
            actions.push(51);
        }
        if self.statistics.profile_page > 0 {
            actions.push(52);
        }
        if self.statistics.profile_has_next {
            actions.push(53);
        }
        if !self.statistics.filters() && self.statistics.profile_pending_delete.is_none() {
            actions.push(57);
        }
        actions.push(54);
        actions
    }
    fn profile_back(&mut self) {
        if self.statistics.profile_delete_target.is_some() {
            self.statistics.profile_delete_target = None;
            self.statistics.profile_cursor = 0;
            return;
        }
        if self.statistics.profile_deleting {
            self.statistics.profile_deleting = false;
            self.statistics.profile_cursor = 57;
            return;
        }
        if self.statistics.profile_creating {
            self.statistics.profile_creating = false;
            self.statistics.profile_cursor = 50;
            self.statistics.profile_error = None;
        } else if !self.statistics.profile_search.is_empty() {
            self.statistics.profile_search.clear();
            self.statistics.profile_page = 0;
            self.statistics.profile_cursor = 0;
            self.refresh_profiles();
        } else {
            self.leave_profiles();
        }
    }
    /// Back to the page that has asked.
    fn leave_profiles(&mut self) {
        let target = self.statistics.profile_target.take();
        self.game.state = target.map_or(AppState::PlayerSelect, |target| target.page());
    }
    /// Persist the selected identities immediately, including explicit guests.
    pub(super) fn save_setup_profiles(&mut self) {
        if self.game.state == AppState::Party {
            self.save_party_setup();
            self.save_settings();
            return;
        }
        let challenge = self.game.state == AppState::ChallengeSetup;
        let players = self.setup_players();
        let names = players.names[..players.num_players].to_vec();
        let ids = players.profile_ids[..players.num_players].to_vec();
        if challenge {
            self.settings.challenge_player_names = names;
            self.settings.challenge_player_ids = ids;
        } else {
            self.settings.player_names = names;
            self.settings.player_ids = ids;
        }
        self.save_settings();
    }

    pub(super) fn choose_profile(&mut self, index: usize) {
        if self.statistics.profile_delete_target.is_some() {
            if index == 59 || index == 54 {
                self.profile_back();
                return;
            }
            if index == 58 && self.statistics.profile_pending_delete.is_none() {
                let id = self
                    .statistics
                    .profile_delete_target
                    .as_ref()
                    .and_then(|p| p.id.clone())
                    .unwrap();
                let result = self
                    .statistics
                    .worker
                    .as_mut()
                    .ok_or_else(|| "the worker is not running".to_string())
                    .and_then(|w| w.enqueue(Write::DeleteProfile(id.clone())));
                match result {
                    Ok(()) => {
                        self.statistics.unsaved_news = true;
                        self.statistics.profile_pending_delete = Some(id);
                        self.statistics.profile_cursor = 54;
                    }
                    Err(e) => self.statistics.profile_failed(&e),
                }
            }
            return;
        }
        if index == 57
            && !self.statistics.filters()
            && self.statistics.profile_pending_delete.is_none()
        {
            self.statistics.profile_deleting = !self.statistics.profile_deleting;
            self.statistics.profile_cursor = self.profile_actions().first().copied().unwrap_or(54);
            return;
        }
        if self.statistics.profile_deleting
            && self.statistics.profile_pending_delete.is_some()
            && index < data::PROFILE_PAGE_SIZE
        {
            return;
        }
        if self.statistics.profile_deleting
            && index < data::PROFILE_PAGE_SIZE
            && !self.statistics.profile_loading
        {
            if let Some(person) = self.statistics.profiles.get(index).cloned() {
                self.statistics.profile_delete_target = Some(person);
                self.statistics.profile_cursor = 59;
                self.statistics.profile_error = None;
            }
            return;
        }
        match index {
            50 if !self.statistics.filters() => {
                self.statistics.profile_creating = true;
                self.statistics.profile_name.clear();
                self.statistics.profile_cursor = 56;
                self.statistics.profile_error = None;
                return;
            }
            52 | 53 => {
                if (index == 52 && self.statistics.profile_page > 0)
                    || (index == 53 && self.statistics.profile_has_next)
                {
                    if index == 52 {
                        self.statistics.profile_page -= 1;
                    } else {
                        self.statistics.profile_page += 1;
                    }
                    self.statistics.profile_cursor = 0;
                    self.refresh_profiles();
                }
                return;
            }
            54 => {
                self.profile_back();
                return;
            }
            56 => {
                self.statistics.profile_cursor = 56;
                return;
            }
            _ => {}
        }
        let p = match index {
            55 if self.statistics.profile_creating => {
                let name = self.statistics.profile_name.trim();
                if name.is_empty() {
                    self.statistics.profile_error = Some("Enter a name for the new profile.");
                    self.statistics.profile_cursor = 56;
                    return;
                }
                Person::named(name.chars().take(24).collect())
            }
            51 => Person::guest(String::new()),
            i if i < data::PROFILE_PAGE_SIZE && !self.statistics.profile_loading => {
                let Some(p) = self.statistics.profiles.get(i) else {
                    return;
                };
                p.clone()
            }
            _ => return,
        };
        if self.statistics.filters() {
            let ui = &mut self.statistics.ui;
            if ui.player_detail() {
                if p.id.is_none() {
                    let own = [data::View::Contestants, data::View::Averages];
                    let page = rsing_ui::stats::ENTRIES[ui.tab].view;
                    let stays = own.contains(&page);
                    ui.show(if stays { page } else { data::View::Players });
                } else {
                    ui.detail_label = p.name.clone();
                }
            }
            ui.query.player = p.id.unwrap_or_default();
            ui.rewind();
            self.leave_profiles();
            self.refresh_stats();
            return;
        }
        if let Some(ProfileTarget::Guest(guest)) = &self.statistics.profile_target {
            let guest = guest.clone();
            if p.id.is_some() {
                if p.id == self.statistics.profile_pending_delete {
                    return;
                }
                self.statistics.write(Write::Profile(p.clone()));
            }
            self.assign_profile(&guest, p);
            self.statistics.profile_creating = false;
            self.leave_profiles();
            return;
        }
        let (setup, slot) = match self.statistics.profile_target {
            Some(ProfileTarget::Sing(slot)) => (None, slot),
            Some(ProfileTarget::Setup(kind, slot)) => (Some(kind), slot),
            _ => return,
        };
        if p.id.is_some() {
            if p.id == self.statistics.profile_pending_delete {
                return;
            }
            let players = self.players_of(setup);
            if players
                .profile_ids
                .iter()
                .take(players.num_players)
                .enumerate()
                .any(|(i, id)| i != slot && *id == p.id)
            {
                self.statistics.profile_error = Some("This player is already in the roster.");
                return;
            }
            if !self.statistics.can_start() {
                return;
            }
            self.statistics.write(Write::Profile(p.clone()));
        }
        let players = self.players_of(setup);
        players.names[slot] = p.name;
        players.profile_ids[slot] = p.id;
        players.selected_profile();
        self.statistics.profile_creating = false;
        self.leave_profiles();
        self.save_setup_profiles();
        self.ui_motion
            .queue_profile(self.game.state, self.app_time_ms);
    }
    pub(super) fn move_profile_focus(&mut self, key: KeyCode) {
        let actions = self.profile_actions();
        let current = self.statistics.profile_cursor;
        let pos = actions.iter().position(|&a| a == current).unwrap_or(0);
        let backwards = matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowUp)
            || (key == KeyCode::Tab && self.modifiers.shift_key());
        let delta = if backwards { -1 } else { 1 };
        let next = if key == KeyCode::Tab {
            (pos as i32 + delta).rem_euclid(actions.len() as i32) as usize
        } else if !self.statistics.profile_creating
            && current < data::PROFILE_PAGE_SIZE
            && matches!(key, KeyCode::ArrowUp | KeyCode::ArrowDown)
        {
            (pos as i32 + delta * 3).clamp(0, self.statistics.profiles.len() as i32) as usize
        } else {
            (pos as i32 + delta).clamp(0, actions.len() as i32 - 1) as usize
        };
        self.statistics.profile_cursor = actions[next];
    }
    pub(super) fn profiles_key(&mut self, key: KeyCode, typed: Option<char>) {
        if self.statistics.profile_delete_target.is_some()
            && !matches!(
                key,
                KeyCode::Escape
                    | KeyCode::Tab
                    | KeyCode::ArrowUp
                    | KeyCode::ArrowDown
                    | KeyCode::ArrowLeft
                    | KeyCode::ArrowRight
                    | KeyCode::Enter
                    | KeyCode::NumpadEnter
                    | KeyCode::F5
            )
        {
            return;
        }
        match key {
            KeyCode::Escape => self.profile_back(),
            KeyCode::Tab
            | KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight => self.move_profile_focus(key),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let cursor = self.statistics.profile_cursor;
                self.choose_profile(if cursor == 56 { 55 } else { cursor });
            }
            KeyCode::F3
                if !self.statistics.profile_creating && !self.statistics.profile_deleting =>
            {
                self.choose_profile(50)
            }
            KeyCode::F4
                if !self.statistics.profile_creating && !self.statistics.profile_deleting =>
            {
                self.choose_profile(51)
            }
            KeyCode::F5 => {
                if let Some(w) = &mut self.statistics.worker {
                    w.retry();
                }
                self.refresh_profiles();
            }
            KeyCode::PageUp | KeyCode::PageDown if !self.statistics.profile_creating => {
                self.choose_profile(if key == KeyCode::PageUp { 52 } else { 53 });
            }
            _ => {
                let creating = self.statistics.profile_creating;
                let value = if creating {
                    &mut self.statistics.profile_name
                } else {
                    &mut self.statistics.profile_search
                };
                if key == KeyCode::Backspace {
                    value.pop();
                } else if let Some(c) = typed.filter(|c| !c.is_control()) {
                    if value.chars().count() < 24 {
                        value.push(c);
                    }
                } else {
                    return;
                }
                if creating {
                    self.statistics.profile_cursor = 56;
                    self.statistics.profile_error = None;
                } else {
                    self.statistics.profile_page = 0;
                    self.statistics.profile_cursor = 0;
                    self.refresh_profiles();
                }
            }
        }
    }
    /// Take over the singers of the setup: selected profiles or explicit
    /// guests. Returns false while the setup needs a correction.
    pub(super) fn resolve_roster(&mut self) -> bool {
        if !self.statistics.can_start() {
            return false;
        }
        let players = self.setup_players();
        // Increasing the count can reactivate a hidden slot whose identity was
        // selected elsewhere in the meantime. Keep setup visible for correction.
        for i in 0..players.num_players {
            if players.profile_ids[i].is_some()
                && players.profile_ids[..i].contains(&players.profile_ids[i])
            {
                players.focus = i;
                players.editing = i;
                self.statistics.notice = Some(TWICE);
                return false;
            }
        }
        self.statistics.roster = players
            .result()
            .into_iter()
            .enumerate()
            .map(|(i, name)| Person {
                id: players.profile_ids[i].clone(),
                name,
            })
            .collect();
        true
    }
}
/// How the statistics number the parts: 0 is a solo song.
pub(super) fn part_number(part: Option<rsing_format::Part>) -> u8 {
    part.map_or(0, |part| part.index() as u8 + 1)
}
/// Whether the screen shows [`Statistics::status`]. The song selection has the
/// queue of a `medley` in its place.
pub(super) fn shows_save_status(state: AppState, medley: bool) -> bool {
    match state {
        AppState::SongSelect => !medley,
        AppState::Results
        | AppState::ChallengeTable
        | AppState::ChallengeRound
        | AppState::Stats
        | AppState::Profiles
        | AppState::PlayerSelect
        | AppState::ChallengeSetup
        | AppState::Party
        | AppState::MainMenu
        | AppState::SingMenu
        | AppState::PartyMenu => true,
        _ => false,
    }
}
pub(super) fn draw_save_status(
    status: &'static str,
    ink: rsing_render::Color,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let scale = rsing_ui::viewport_scale(w, h);
    // While the recording rests, the buttons keep their usual meaning.
    let shown = if status == PAUSED {
        tr(PAUSED).into()
    } else {
        pad::hint(status)
    };
    rsing_ui::starlight::label(
        text,
        gpu,
        list,
        &shown,
        24.0 * scale,
        h - 24.0 * scale,
        FontSpec::body(13.0 * scale),
        ink,
        w - 48.0 * scale,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_profiles(
    stats: &Statistics,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = rsing_ui::viewport_scale(w, h);
    let mut c = rsing_ui::stats::Canvas {
        gpu,
        text,
        list,
        hits,
        scale: s,
        left: (w - 1280.0 * s) / 2.0,
    };
    if let Some(person) = &stats.profile_delete_target {
        c.label(tr("Delete profile?"), 80.0, 80.0, 38.0, 1120.0, ACCENT);
        c.label(
            &format!(
                "{} · {}",
                person.name,
                data::short_id(person.id.as_deref().unwrap_or(""))
            ),
            80.0,
            160.0,
            28.0,
            1120.0,
            TEXT,
        );
        c.label(
            tr("The profile disappears from player selection. All statistics are kept."),
            80.0,
            225.0,
            22.0,
            1120.0,
            TEXT_DIM,
        );
        if stats.profile_pending_delete.is_some() {
            c.label(tr("Saving statistics…"), 80.0, 300.0, 24.0, 1120.0, TEXT);
            c.button(
                tr("Back"),
                [80.0, 390.0, 350.0, 52.0],
                Action::Profile(54),
                true,
            );
        } else {
            for (id, label, x) in [(59, "Cancel", 80.0), (58, "Delete profile", 460.0)] {
                let r = [x, 330.0, 350.0, 52.0];
                c.button(tr(label), r, Action::Profile(id), false);
                if stats.profile_cursor == id {
                    let rect = c.rect(r[0], r[1], r[2], r[3]);
                    c.list
                        .rrect(rect.x, rect.y, rect.w, rect.h, 8.0 * s, ACCENT2);
                    rsing_ui::starlight::button_content(
                        c.text,
                        c.gpu,
                        c.list,
                        tr(label),
                        rect,
                        FontSpec::body(17.0 * s),
                        SCRIM,
                        None,
                    );
                }
            }
        }
        if let Some(error) = stats.profile_error {
            c.label(tr(error), 80.0, 470.0, 18.0, 1120.0, TEXT);
            c.label(
                tr("F5: retry saving · F6: continue without recording"),
                80.0,
                510.0,
                17.0,
                1120.0,
                TEXT_DIM,
            );
        }
        return;
    }
    c.label(
        tr(if stats.profile_creating {
            "New profile"
        } else {
            "Choose player profile"
        }),
        80.0,
        35.0,
        42.0,
        1100.0,
        ACCENT,
    );
    c.label(
        &stats.profile_label,
        80.0,
        95.0,
        22.0,
        1100.0,
        rsing_render::TEXT_DIM,
    );
    if stats.profile_creating {
        c.label(
            tr("Enter a name for the new profile."),
            80.0,
            160.0,
            24.0,
            1100.0,
            rsing_render::TEXT,
        );
        c.button(
            &format!("{} |", stats.profile_name),
            [80.0, 220.0, 1120.0, 64.0],
            Action::Profile(56),
            stats.profile_cursor == 56,
        );
        for (label, id, x) in [(tr("Create profile"), 55, 80.0), (tr("Cancel"), 54, 460.0)] {
            c.button(
                label,
                [x, 330.0, 350.0, 52.0],
                Action::Profile(id),
                stats.profile_cursor == id || (id == 55 && stats.profile_cursor == 56),
            );
        }
    } else {
        c.label(
            tr(if stats.profile_deleting {
                "Choose a profile to delete. Statistics are kept."
            } else {
                "Recently played first · Type to search"
            }),
            80.0,
            135.0,
            21.0,
            1100.0,
            rsing_render::TEXT_DIM,
        );
        c.label(
            &format!("{}: {}", tr("Search"), stats.profile_search),
            80.0,
            174.0,
            22.0,
            1100.0,
            rsing_render::TEXT,
        );
        if stats.profile_loading {
            c.label(
                tr("Loading statistics…"),
                80.0,
                235.0,
                24.0,
                1100.0,
                rsing_render::TEXT,
            );
        } else {
            for (i, p) in stats.profiles.iter().enumerate() {
                let x = 80.0 + (i % 3) as f32 * 380.0;
                let y = 225.0 + (i / 3) as f32 * 82.0;
                let active = i == stats.profile_cursor;
                c.button("", [x, y, 360.0, 70.0], Action::Profile(i), active);
                let name_rect = c.rect(x, y + 4.0, 360.0, 38.0);
                rsing_ui::starlight::button_content(
                    c.text,
                    c.gpu,
                    c.list,
                    &p.name,
                    name_rect,
                    FontSpec::body(23.0 * s),
                    if active { ACCENT } else { rsing_render::TEXT },
                    None,
                );
                let id_rect = c.rect(x, y + 41.0, 360.0, 23.0);
                rsing_ui::starlight::button_content(
                    c.text,
                    c.gpu,
                    c.list,
                    &data::short_id(p.id.as_deref().unwrap_or("")),
                    id_rect,
                    FontSpec::body(14.0 * s),
                    rsing_render::TEXT_DIM,
                    None,
                );
            }
            if stats.profiles.is_empty() {
                c.label(
                    tr("No matching player profile."),
                    80.0,
                    245.0,
                    23.0,
                    1100.0,
                    rsing_render::TEXT,
                );
            }
        }
        let filter = stats.filters();
        if !filter && stats.profile_pending_delete.is_none() {
            c.button(
                tr(if stats.profile_deleting {
                    "Done"
                } else {
                    "Delete profile"
                }),
                [920.0, 92.0, 280.0, 38.0],
                Action::Profile(57),
                stats.profile_cursor == 57 || stats.profile_deleting,
            );
        }
        if !filter && !stats.profile_deleting {
            c.button(
                tr("New profile"),
                [80.0, 568.0, 280.0, 48.0],
                Action::Profile(50),
                stats.profile_cursor == 50,
            );
        }
        if !stats.profile_deleting {
            c.button(
                tr(match stats.profile_target {
                    Some(ProfileTarget::Filter) => "All players",
                    Some(ProfileTarget::Guest(_)) => rsing_ui::ultrastar_panel::KEEP_NAME,
                    _ => "Guest",
                }),
                [380.0, 568.0, 240.0, 48.0],
                Action::Profile(51),
                stats.profile_cursor == 51,
            );
        }
        if stats.profile_page > 0 {
            c.button(
                "‹",
                [650.0, 568.0, 60.0, 48.0],
                Action::Profile(52),
                stats.profile_cursor == 52,
            );
        }
        c.label(
            &numbered("Page {n}", stats.profile_page + 1),
            725.0,
            580.0,
            20.0,
            145.0,
            rsing_render::TEXT_DIM,
        );
        if stats.profile_has_next {
            c.button(
                "›",
                [870.0, 568.0, 60.0, 48.0],
                Action::Profile(53),
                stats.profile_cursor == 53,
            );
        }
        c.button(
            tr("Back"),
            [960.0, 568.0, 240.0, 48.0],
            Action::Profile(54),
            stats.profile_cursor == 54,
        );
    }
    let choose = pad::hint("Arrows / Tab: choose · Enter: select · PgUp/PgDn: page · Esc: back");
    if let Some(error) = stats.profile_error {
        c.label(tr(error), 80.0, 632.0, 19.0, 1100.0, rsing_render::TEXT);
    }
    c.label(
        if stats.profile_creating { "" } else { &choose },
        80.0,
        676.0,
        17.0,
        1100.0,
        rsing_render::TEXT_DIM,
    );
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use rsing_library::stats::{Finish, Query, Score, Start, Store, View};
    fn app() -> App {
        let mut app = App::from_library(
            Vec::new(),
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        );
        app.statistics.worker = Some(Worker::open(None));
        drain(&mut app);
        app
    }
    pub(crate) fn drain(app: &mut App) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            app.poll_statistics();
            if app.statistics.worker.as_ref().unwrap().saved() {
                break;
            }
            assert!(
                app.statistics.worker.as_ref().unwrap().error.is_none(),
                "{:?}",
                app.statistics.worker.as_ref().unwrap().error
            );
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    /// The message stood in the corner of every menu for the whole evening.
    #[test]
    fn saved_statistics_are_news_for_a_moment_only() {
        let mut app = app();
        assert_eq!(app.statistics.status(), "", "nothing was sung yet");
        app.statistics
            .write(Write::Profile(Person::named("Alex".into())));
        assert_eq!(app.statistics.status(), "Saving statistics…");
        drain(&mut app);
        assert_eq!(app.statistics.status(), "Statistics saved");
        let at = app.statistics.saved_at.unwrap();
        app.statistics.saved_at = at.checked_sub(SAVED_FOR);
        assert_eq!(app.statistics.status(), "");
        app.statistics.suspended = true;
        assert_eq!(app.statistics.status(), PAUSED, "this one stays");
    }
    #[test]
    fn the_best_results_belong_to_the_song_that_was_asked_for_last() {
        let songs = ["a", "b"].map(|name| rsing_library::SongIndexEntry {
            medley: None,
            title: name.into(),
            lyrics: Default::default(),
            artist: "Test".into(),
            txt_path: format!("{name}.txt").into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: String::new(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: rsing_library::SongFacts {
                key: name.into(),
                ..Default::default()
            },
        });
        let mut statistics = Statistics::default();
        let settings = rsing_library::Settings::default();
        let best = data::BestResult {
            score: 7_000,
            ..Default::default()
        };
        statistics.request_leaders(&songs[0].facts.key, 3);
        let asked = statistics.leaders_request;
        statistics.leaders = Some([vec![best.clone()], vec![best.clone()], vec![best]]);
        // The same question in every frame.
        statistics.request_leaders(&songs[0].facts.key, 3);
        assert_eq!(statistics.leaders_request, asked);
        assert_eq!(statistics.leaders_of(songs.first(), &settings).len(), 1);
        assert!(statistics.leaders_of(songs.get(1), &settings).is_empty());
        assert!(statistics.leaders_of(None, &settings).is_empty());
        // Another song is another question.
        statistics.request_leaders(&songs[1].facts.key, 3);
        assert_ne!(statistics.leaders_request, asked);
        assert!(statistics.leaders_of(songs.first(), &settings).is_empty());
    }
    #[test]
    fn opening_another_tab_keeps_the_old_rows_for_a_moment() {
        let mut app = app();
        app.open_stats();
        await_page(&mut app);
        app.key_down(KeyCode::ArrowDown, None);
        let ui = &app.statistics.ui;
        assert_eq!((ui.tab, ui.loading), (1, true));
        assert_eq!(ui.waited_ms, 0.0);
        await_page(&mut app);
        assert!(!app.statistics.ui.page.headers.is_empty());
    }
    fn await_page(app: &mut App) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.statistics.ui.loading {
            app.poll_statistics();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    pub(crate) fn session(app: &mut App, completed: bool) -> GameplaySession {
        let song =
            rsing_format::parse_song("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n: 0 4 0 Test\nE\n");
        let clock = Arc::new(SongClock::new());
        let mut audio = AudioPlayer::new(Some(clock.clone()));
        audio.load_decoded(Arc::new(rsing_audio::DecodedAudio {
            samples: vec![0.0; 1000],
            channels: 1,
            sample_rate: 1000,
        }));
        let singers = app.game.players.names.len();
        let easy = rsing_scoring::Difficulty::Easy;
        let mut engine =
            rsing_ui::GameplayEngine::new(&song, singers, 44100, 2048, clock.clone(), easy);
        engine.set_player_difficulties(&app.round_difficulties(singers));
        let recording = app.record_start(&song, "Pop", &engine);
        if completed {
            audio
                .core()
                .lock()
                .unwrap()
                .consume(&mut vec![0.0; 1000], 1000, 1, &clock);
        }
        GameplaySession {
            voices: rsing_ui::SongVoice::all(&song),
            song,
            engine,
            audio,
            video: None,
            mic: rsing_platform::mic::MicCapture::new(44100, 2048, app.game.players.names.len()),
            num_players: app.game.players.names.len(),
            names: app.game.players.names.clone(),
            recording,
            show: Default::default(),
            audio_duration_ms: Some(1000.0),
            audio_started: true,
            paused: false,
            playback: Default::default(),
        }
    }
    #[test]
    fn the_results_know_the_best_score_before_this_round() {
        let mut app = app();
        app.game.players.names = vec!["Alex".into()];
        app.statistics.roster = vec![Person::guest("Alex".into())];
        let mut sing = |changed: bool, expected: &[Option<i64>]| {
            app.game.state = AppState::Gameplay;
            let mut round = session(&mut app, true);
            round.recording.as_mut().unwrap().changed = changed;
            app.screen = Screen::Gameplay(Box::new(round));
            app.finish_song();
            assert_eq!(app.game.state, AppState::Results);
            drain(&mut app);
            // The answer is a separate message after the saved result.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while app.statistics.song_records != expected && std::time::Instant::now() < deadline {
                app.poll_statistics();
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert_eq!(app.statistics.song_records, expected);
        };
        sing(false, &[None]);
        sing(false, &[Some(0)]);
        // A round with two difficulties competes with nothing.
        sing(true, &[]);
    }
    #[test]
    fn the_count_in_learns_who_holds_the_record() {
        let mut app = app();
        app.game.players.names = vec!["Alex".into()];
        app.statistics.roster = vec![Person::guest("Alex".into())];
        app.game.state = AppState::Gameplay;
        let round = session(&mut app, true);
        let song = round.song.clone();
        app.screen = Screen::Gameplay(Box::new(round));
        app.finish_song();
        drain(&mut app);
        let mut ask = |difficulty: &str| {
            app.counting = Default::default();
            let singers = vec![(0, difficulty.to_string())];
            app.statistics.request_holders(&song, singers);
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(300);
            while app.counting.records.is_empty() && std::time::Instant::now() < deadline {
                app.poll_statistics();
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let record = app.counting.records.pop().flatten();
            record.map(|record| (record.score, record.holder))
        };
        assert_eq!(ask("easy"), Some((0, "Alex".into())));
        assert_eq!(ask("hard"), None);
    }
    #[test]
    fn the_song_list_learns_of_every_saved_round() {
        let mut app = app();
        app.game.players.names = vec!["Alex".into()];
        app.statistics.roster = vec![Person::guest("Alex".into())];
        for plays in 1..3 {
            app.game.state = AppState::Gameplay;
            let round = session(&mut app, true);
            let key = data::fingerprint(&round.song).unwrap();
            app.screen = Screen::Gameplay(Box::new(round));
            app.finish_song();
            let past = |app: &App| app.statistics.songs.as_ref()?.get(&key).cloned();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while past(&app).is_none_or(|past| past.plays < plays) {
                assert!(std::time::Instant::now() < deadline, "round {plays}");
                app.poll_statistics();
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let past = past(&app).unwrap();
            assert_eq!(past.plays, plays);
            assert_eq!(past.best.iter().flatten().flatten().count(), 1);
            assert_eq!(past.own, data::PartRecords::default(), "nobody was chosen");
        }
    }
    #[test]
    fn profile_deletion_requires_confirmation_and_clears_only_future_selections() {
        let mut app = app();
        let person = Person::named("Keep my scores".into());
        let id = person.id.clone().unwrap();
        app.statistics.write(Write::Profile(person.clone()));
        drain(&mut app);
        app.settings.player_names = vec![person.name.clone()];
        app.settings.player_ids = vec![Some(id.clone())];
        app.settings.challenge_player_names = vec![person.name.clone()];
        app.settings.challenge_player_ids = vec![Some(id.clone())];
        app.start_sing();
        app.open_profiles();
        await_profiles(&mut app);
        app.choose_profile(57);
        app.choose_profile(0);
        assert_eq!(app.statistics.profile_cursor, 59);
        app.key_down(KeyCode::Enter, None); // Default Cancel.
        assert!(app.statistics.profile_delete_target.is_none());
        assert_eq!(app.statistics.profiles.len(), 1);
        app.choose_profile(0);
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.profile_cursor, 58);
        app.key_down(KeyCode::Enter, None);
        drain(&mut app);
        await_profiles(&mut app);
        assert!(app.statistics.profiles.is_empty());
        assert!(app.statistics.profile_pending_delete.is_none());
        assert_eq!(app.settings.player_ids[0], None);
        assert_eq!(app.settings.challenge_player_ids[0], None);
        assert!(app.player_select.names[0].is_empty());
        app.statistics.profile_target = Some(ProfileTarget::Filter);
        app.refresh_profiles();
        await_profiles(&mut app);
        assert_eq!(app.statistics.profiles[0].id, Some(id));
    }
    #[test]
    fn saved_sing_roster_focuses_sing_on_entry_and_return() {
        let mut app = app();
        app.settings.player_names = vec!["Alex".into(), "Sam".into()];
        app.start_sing();
        assert_eq!(app.player_select.focus, app.player_select.start_focus());
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        assert_eq!(app.player_select.focus, app.player_select.start_focus());
        app.player_select.focus = 0;
        app.start_sing();
        assert_eq!(app.player_select.focus, app.player_select.start_focus());
        app.settings.player_names.clear();
        app.start_sing();
        assert_eq!(app.player_select.focus, 0);
    }
    #[test]
    fn statistics_filters_navigate_until_enter_locks_value_editing() {
        let mut app = app();
        app.open_stats();
        app.statistics.ui.tab(1);
        app.statistics.ui.filters_open = true;
        for filter in 3..=6 {
            app.statistics.ui.focus = filter;
            let original = app.statistics.ui.query.clone();
            let days = app.statistics.ui.days;
            app.key_down(KeyCode::ArrowRight, None);
            assert_ne!(app.statistics.ui.focus, filter);
            assert_eq!(app.statistics.ui.query, original);
            assert_eq!(app.statistics.ui.days, days);
            app.statistics.ui.focus = filter;
            let generation = app.statistics.ui.generation;
            app.key_down(KeyCode::Enter, None);
            assert!(app.statistics.ui.adjusting);
            assert_eq!(app.statistics.ui.generation, generation);
            assert_eq!(app.statistics.ui.query, original);
            for key in [KeyCode::Tab, KeyCode::ArrowUp, KeyCode::ArrowDown] {
                app.key_down(key, None);
                assert!(app.statistics.ui.adjusting);
                assert_eq!(app.statistics.ui.focus, filter);
            }
            app.key_down(KeyCode::ArrowLeft, None);
            assert_eq!(app.statistics.ui.focus, filter);
            assert_ne!(app.statistics.ui.query, original);
            await_page(&mut app);
            assert!(app.statistics.ui.adjusting); // Query replies must not end editing.
            app.key_down(KeyCode::NumpadEnter, None);
            assert!(!app.statistics.ui.adjusting);
            let changed = app.statistics.ui.query.clone();
            app.key_down(KeyCode::ArrowRight, None);
            assert_ne!(app.statistics.ui.focus, filter);
            assert_eq!(app.statistics.ui.query, changed);
            app.statistics.ui.focus = filter;
            app.key_down(KeyCode::Enter, None);
            app.key_down(KeyCode::Escape, None);
            assert_eq!(app.game.state, AppState::Stats);
            assert!(!app.statistics.ui.adjusting);
        }
        app.statistics.ui.focus = 5;
        app.stats_action(5, 1); // The mouse cycles directly.
        assert!(!app.statistics.ui.adjusting);
    }
    #[test]
    fn statistics_keyboard_opens_categories_filters_sorting_and_history() {
        let mut app = app();
        app.open_stats();
        app.statistics.ui.loading = false;
        app.statistics.ui.focus = 22;
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.statistics.ui.query.view, View::Highscores);
        app.statistics.ui.loading = false;
        app.statistics.ui.focus = 14;
        app.key_down(KeyCode::Enter, None);
        assert!(app.statistics.ui.filters_open);
        // Without a filter there is nothing to reset.
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.ui.focus, 2);
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.ui.focus, 3);
        app.key_down(KeyCode::Enter, None);
        assert!(app.statistics.ui.adjusting);
        assert!(app.statistics.ui.query.difficulty.is_empty());
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.statistics.ui.query.difficulty, "easy");
        app.key_down(KeyCode::Enter, None);
        assert!(!app.statistics.ui.adjusting);
        app.statistics.ui.focus = 15;
        app.key_down(KeyCode::Enter, None);
        assert!(app.statistics.ui.query.difficulty.is_empty());
        app.statistics.ui.page.headers = vec!["Song", "Points", "Date"];
        app.statistics.ui.focus = 13;
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.statistics.ui.sort_focus, 1);
        assert_eq!(app.statistics.ui.query.sort_column, None);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.statistics.ui.query.sort_column, Some(1));
        app.key_down(KeyCode::Enter, None);
        assert!(app.statistics.ui.query.reverse);
        app.statistics.ui.focus = 14;
        app.key_down(KeyCode::Enter, None);
        assert!(!app.statistics.ui.filters_open);
        app.modifiers = ModifiersState::SHIFT;
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.ui.focus, 5);
        app.statistics.ui.show(View::Players);
        app.statistics.ui.query.player = "synthetic-player".into();
        app.statistics.ui.query.view = View::PlayerScores;
        app.statistics.profile_target = Some(ProfileTarget::Filter);
        app.choose_profile(51); // All players leaves an individual score summary.
        assert_eq!(app.statistics.ui.query.view, View::Players);
        assert!(app.statistics.ui.query.player.is_empty());
        app.stats_action(23, 0);
        assert_eq!(app.statistics.ui.query.view, View::History);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::MainMenu);
    }
    #[test]
    fn app_records_completed_aborted_and_failed_attempts_once() {
        let mut app = app();
        app.statistics.roster = (0..4)
            .map(|i| Person::named(format!("Singer {i}")))
            .collect();
        app.game.confirm_players(
            app.statistics
                .roster
                .iter()
                .map(|p| p.name.clone())
                .collect(),
        );
        for status in ["completed", "aborted", "failed"] {
            app.game.state = AppState::Gameplay;
            let s = session(&mut app, status == "completed");
            app.screen = Screen::Gameplay(Box::new(s));
            if status == "aborted" {
                app.abort_song();
            } else {
                app.finish_song();
                app.finish_song();
            }
        }
        drain(&mut app);
        app.open_stats();
        await_page(&mut app);
        assert_eq!(app.statistics.ui.page.summary[0].1, 1);
        assert_eq!(app.statistics.ui.page.summary[1].1, 4);
        assert_eq!(app.statistics.ui.page.total, 12);
        assert!(app.statistics.ui.error.is_none());
    }
    #[test]
    fn challenge_writes_rounds_and_final_ties_through_app() {
        let mut app = app();
        app.statistics.roster = vec![Person::named("A".into()), Person::named("B".into())];
        let challenge = rsing_ui::challenge::Challenge::new(vec!["A".into(), "B".into()], 2, 0);
        let people = app.statistics.roster.clone();
        app.contest.begin(challenge.unwrap().into(), people);
        app.record_contest_start();
        for _ in 0..2 {
            let c = app.contest.challenge_mut().unwrap();
            c.draw_song(&[0], 0.0);
            let names = c
                .current()
                .unwrap()
                .players
                .iter()
                .map(|&i| c.standings[i].name.clone())
                .collect();
            app.game.confirm_players(names);
            app.game.state = AppState::Gameplay;
            let s = session(&mut app, true);
            app.screen = Screen::Gameplay(Box::new(s));
            app.finish_song();
            app.finish_song();
        }
        assert_eq!(app.contest.challenge().unwrap().completed, 2);
        drain(&mut app);
        app.statistics.ui.query.view = View::Contestants;
        app.open_stats();
        await_page(&mut app);
        assert_eq!(app.statistics.ui.page.total, 2);
        for row in &app.statistics.ui.page.rows {
            assert_eq!(row.cells[1].text(), "1");
            assert_eq!(row.cells[3].text(), "1");
            assert_eq!(row.cells[4].text(), "1");
        }
    }
    fn await_profiles(app: &mut App) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.statistics.profile_loading {
            app.poll_statistics();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    #[test]
    fn saved_profiles_load_directly_in_sing_and_challenge() {
        let settings = rsing_library::Settings {
            player_names: vec!["Alex".into(), "Sam".into()],
            player_ids: vec![Some("alex-id".into()), Some("sam-id".into())],
            ..Default::default()
        };
        let mut app = App::from_library(
            Vec::new(),
            settings.clone(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        );
        assert_eq!(
            app.challenge_setup.players.names[..2],
            settings.player_names
        );
        assert_eq!(
            app.challenge_setup.players.profile_ids[..2],
            settings.player_ids
        );
        app.start_sing();
        assert_eq!(app.player_select.profile_ids[..2], settings.player_ids);
        assert_eq!(app.game.state, AppState::PlayerSelect);
    }

    #[test]
    fn profile_choices_survive_restart_before_starting_either_mode() {
        let mut app = app();
        app.player_select.num_players = 2;
        for state in [AppState::PlayerSelect, AppState::ChallengeSetup] {
            app.game.state = state;
            if state == AppState::ChallengeSetup {
                app.challenge_setup = rsing_ui::challenge::Setup::new(&vec![String::new(); 9]);
            }
            let count = app.setup_players().num_players;
            for i in 0..count {
                app.setup_players().editing = i;
                app.open_profiles();
                await_profiles(&mut app);
                app.choose_profile(50);
                app.statistics.profile_name = format!("{state:?} {i}");
                app.choose_profile(55);
                assert_eq!(app.game.state, state);
            }
            // Explicit Guest is remembered too, without borrowing a Sing ID.
            app.setup_players().editing = count - 1;
            app.open_profiles();
            app.choose_profile(51);
            let expected = app.setup_players().names[..count].to_vec();
            let ids = app.setup_players().profile_ids[..count].to_vec();
            let mut restarted = App::from_library(
                Vec::new(),
                app.settings.clone(),
                rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                    "/nonexistent-rsing-test-themes",
                )),
            );
            restarted.game.state = state;
            let restored = restarted.setup_players();
            assert_eq!(restored.num_players, count);
            assert_eq!(restored.names[..count], expected);
            assert_eq!(restored.profile_ids[..count], ids);
            assert!(ids[count - 1].is_none());
        }
        assert_eq!(app.settings.player_names.len(), 2);
        assert_eq!(app.settings.challenge_player_names.len(), 9);
    }

    #[test]
    fn keyboard_creates_selects_and_starts_without_name_resolution() {
        let mut app = app();
        app.game.state = AppState::PlayerSelect;
        app.player_select.names[0] = "Legacy guest".into();
        app.key_down(KeyCode::Enter, None);
        await_profiles(&mut app);
        assert_eq!(app.game.state, AppState::Profiles);
        assert!(app.statistics.profile_search.is_empty());
        assert_eq!(app.statistics.profile_cursor, 50); // Empty grid focuses New.
        app.key_down(KeyCode::Enter, None);
        assert!(app.statistics.profile_creating);
        app.key_down(KeyCode::Enter, None); // Empty names stay in the form.
        assert!(app.statistics.profile_error.is_some());
        for ch in "Alex".chars() {
            app.key_down(KeyCode::KeyA, Some(ch));
        }
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        let id = app.player_select.profile_ids[0].clone();
        assert!(id.is_some());
        assert_eq!(app.player_select.focus, app.player_select.start_focus());
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(app.statistics.roster[0].id, id);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.player_select.focus, app.player_select.start_focus());
        app.key_down(KeyCode::ArrowUp, None);
        app.key_down(KeyCode::Enter, None);
        await_profiles(&mut app);
        assert_eq!(app.statistics.profiles.len(), 1);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.player_select.profile_ids[0], id);
    }
    #[test]
    fn picker_pages_filters_cancels_and_selects_guests_by_keyboard() {
        let mut app = app();
        for i in 0..26 {
            app.statistics
                .write(Write::Profile(Person::named(format!("Singer {i:02}"))));
        }
        drain(&mut app);
        app.game.state = AppState::PlayerSelect;
        app.key_down(KeyCode::Enter, None);
        await_profiles(&mut app);
        assert_eq!(app.statistics.profiles.len(), 12);
        assert!(app.statistics.profile_has_next);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.statistics.profile_cursor, 3);
        let mut seen: std::collections::HashSet<_> = app
            .statistics
            .profiles
            .iter()
            .map(|p| p.id.clone())
            .collect();
        app.key_down(KeyCode::PageDown, None);
        await_profiles(&mut app);
        assert_eq!(app.statistics.profiles.len(), 12);
        seen.extend(app.statistics.profiles.iter().map(|p| p.id.clone()));
        app.key_down(KeyCode::PageDown, None);
        await_profiles(&mut app);
        assert_eq!(app.statistics.profiles.len(), 2);
        seen.extend(app.statistics.profiles.iter().map(|p| p.id.clone()));
        assert_eq!(seen.len(), 26);
        assert!(!app.statistics.profile_has_next);
        for ch in "Singer 05".chars() {
            app.key_down(KeyCode::KeyS, Some(ch));
        }
        await_profiles(&mut app);
        assert_eq!(app.statistics.profiles.len(), 1);
        assert_eq!(app.statistics.profiles[0].name, "Singer 05");
        app.key_down(KeyCode::Escape, None); // Clear search first.
        await_profiles(&mut app);
        assert_eq!(app.statistics.profile_page, 0);
        for _ in 0..12 {
            app.key_down(KeyCode::Tab, None);
        }
        assert_eq!(app.statistics.profile_cursor, 50);
        app.key_down(KeyCode::Enter, None);
        app.key_down(KeyCode::KeyX, Some('X'));
        app.key_down(KeyCode::Escape, None);
        assert!(!app.statistics.profile_creating);
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.profile_cursor, 51);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        assert!(app.player_select.profile_ids[0].is_none());
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SongSelect);
    }
    #[test]
    fn a_chosen_profile_reaches_only_its_target() {
        let setup = |kind| ProfileTarget::Setup(kind, 1);
        for (state, target) in [
            (AppState::PlayerSelect, ProfileTarget::Sing(1)),
            (AppState::ChallengeSetup, setup(ContestKind::Single)),
            (AppState::Party, setup(ContestKind::Teams)),
            // Nobody asks for a place of the running contest yet.
            (AppState::Settings, ProfileTarget::Place(1)),
        ] {
            let mut app = app();
            let alex = Person::named("Alex".into());
            app.statistics.write(Write::Profile(alex.clone()));
            drain(&mut app);
            let setups = [None, Some(ContestKind::Single), Some(ContestKind::Teams)];
            for setup in setups {
                app.players_of(setup).num_players = 2;
                app.players_of(setup).editing = 1;
            }
            app.game.state = state;
            if state == AppState::Settings {
                app.open_profiles();
                assert_eq!(app.game.state, state, "nobody has asked");
                app.choose_profile_for(target.clone(), "Player 2".into());
            } else {
                app.open_profiles();
            }
            assert_eq!(app.statistics.profile_target.as_ref(), Some(&target));
            await_profiles(&mut app);
            app.choose_profile(0);
            let with_alex = setups.map(|setup| {
                let ids = app.players_of(setup).profile_ids.clone();
                ids.iter().position(|id| *id == alex.id)
            });
            let expected = match target {
                ProfileTarget::Sing(_) => [Some(1), None, None],
                ProfileTarget::Setup(ContestKind::Single, _) => [None, Some(1), None],
                ProfileTarget::Setup(..) => [None, None, Some(1)],
                _ => [None; 3],
            };
            assert_eq!(with_alex, expected, "{state:?}");
            if expected != [None; 3] {
                assert_eq!(app.game.state, state);
                assert_eq!(app.statistics.profile_target, None);
            }
        }
    }
    #[test]
    fn challenge_profile_duplicates_and_all_setup_controls_are_keyboard_accessible() {
        let mut app = app();
        let p = Person::named("Alex".into());
        app.statistics.write(Write::Profile(p.clone()));
        drain(&mut app);
        app.game.state = AppState::ChallengeSetup;
        app.key_down(KeyCode::Enter, None);
        await_profiles(&mut app);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.challenge_setup.players.editing, 1);
        app.key_down(KeyCode::Enter, None);
        await_profiles(&mut app);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Profiles);
        assert!(app.statistics.profile_error.is_some());
        app.key_down(KeyCode::Tab, None); // New
        app.key_down(KeyCode::Tab, None); // Guest
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChallengeSetup);
        assert_eq!(app.challenge_setup.players.focus, 4); // Start
        app.modifiers = ModifiersState::SHIFT;
        app.key_down(KeyCode::Tab, None); // Rounds
        app.modifiers = ModifiersState::empty();
        app.key_down(KeyCode::Enter, None); // Edit
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.challenge_setup.rounds, 3);
        app.modifiers = ModifiersState::SHIFT;
        app.key_down(KeyCode::Tab, None); // Count; navigation ends editing.
        app.modifiers = ModifiersState::empty();
        app.key_down(KeyCode::Enter, None); // Edit
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.challenge_setup.players.num_players, 3);
        assert_eq!(app.challenge_setup.players.focus, 3);
        app.key_down(KeyCode::ArrowLeft, None);
        app.key_down(KeyCode::Tab, None);
        app.key_down(KeyCode::Tab, None);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChallengeRound);
        assert_eq!(app.statistics.roster[0].id, p.id);
    }
    #[test]
    fn picker_error_keeps_keyboard_guest_and_back_available() {
        let mut app = app();
        app.game.state = AppState::PlayerSelect;
        app.open_profiles();
        await_profiles(&mut app);
        app.statistics.profile_error = Some(UNAVAILABLE);
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.profile_cursor, 51);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::PlayerSelect);
    }
    #[test]
    fn a_library_page_does_not_wait_for_a_history_that_could_not_be_read() {
        let mut app = app();
        app.game.state = AppState::Stats;
        app.statistics.ui.query.view = View::NeverSung;
        app.statistics.songs = None;
        app.refresh_stats();
        assert!(app.statistics.ui.loading);
        app.songs_answered(Err("interrupted".into()));
        assert!(!app.statistics.ui.loading);
        assert_eq!(app.statistics.ui.error.as_deref(), Some(UNAVAILABLE));
        // The next try succeeds. After that a failure takes nothing away.
        app.refresh_stats();
        app.songs_answered(Ok(Default::default()));
        assert!(!app.statistics.ui.loading && app.statistics.ui.error.is_none());
        app.songs_answered(Err("interrupted".into()));
        assert!(app.statistics.songs.is_some() && app.statistics.ui.error.is_none());
    }
    #[test]
    fn the_wheel_and_the_bar_move_a_long_list_from_end_to_end() {
        use winit::event::{MouseButton, MouseScrollDelta};
        let mut app = app();
        let count = data::ROWS_READ * 2;
        let song = |i: usize| rsing_library::SongIndexEntry {
            medley: None,
            title: format!("Song {i:03}"),
            lyrics: Default::default(),
            artist: "Band".into(),
            txt_path: "song.txt".into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: String::new(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: rsing_library::SongFacts {
                key: i.to_string(),
                ..Default::default()
            },
        };
        app.game.library = (0..count).map(song).collect();
        app.statistics.songs = Some(Default::default());
        app.game.state = AppState::Stats;
        app.statistics.ui.show(View::NeverSung);
        app.refresh_stats();
        let end = count - data::PAGE_SIZE;
        // The place for the bar, as the last picture had it.
        let track = Rect::new(1250.0, 100.0, 20.0, 400.0);
        let bar = rsing_ui::pointer::Action::Stats(rsing_ui::stats::SCROLL_BAR, 0);
        app.hit_screen = Some(AppState::Stats);
        app.hit_regions = vec![rsing_ui::pointer::HitRegion::new(track, bar)];
        app.mouse_move([600.0, 300.0]);
        app.mouse_wheel(MouseScrollDelta::LineDelta(0.0, -1.0));
        assert_eq!(app.statistics.ui.top, 3);
        for _ in 0..count {
            app.mouse_wheel(MouseScrollDelta::LineDelta(0.0, -1.0));
            app.follow_stats();
        }
        assert_eq!(app.statistics.ui.top, end);
        assert!(app.statistics.ui.page.first > 0, "the last rows were read");

        // The next picture says again what is where.
        app.hit_screen = Some(AppState::Stats);
        app.mouse_move([1260.0, 499.0]);
        app.mouse_button(MouseButton::Left, true);
        // The mouse may leave the bar while it holds it.
        app.mouse_move([900.0, 0.0]);
        app.follow_stats();
        assert_eq!(
            (app.statistics.ui.top, app.statistics.ui.page.first),
            (0, 0)
        );
        app.mouse_button(MouseButton::Left, false);
        app.mouse_move([900.0, 400.0]);
        assert_eq!(app.statistics.ui.top, 0, "nothing holds it any more");
        assert_eq!(app.game.state, AppState::Stats);
    }
    #[test]
    fn database_errors_reach_players_only_as_a_translated_text() {
        let folder =
            std::env::temp_dir().join(format!("rsing-broken-statistics-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("statistics.sqlite3");
        std::fs::write(&file, "This text is not a database. ".repeat(100)).unwrap();
        let mut app = app();
        app.statistics.worker = Some(Worker::open(Some(file)));
        // The worker reports the cause while a deleted profile waits for it.
        app.statistics.profile_pending_delete = Some("alex-id".into());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.statistics.profile_error.is_none() {
            app.poll_statistics();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let cause = app.statistics.worker.as_ref().unwrap().error.clone();
        assert!(cause.is_some_and(|cause| cause != UNAVAILABLE));
        assert_eq!(app.statistics.profile_error, Some(UNAVAILABLE));
        // The list of profiles fails to load.
        app.statistics.profile_pending_delete = None;
        app.game.state = AppState::PlayerSelect;
        app.open_profiles();
        await_profiles(&mut app);
        assert_eq!(app.statistics.profile_error, Some(UNAVAILABLE));
        drop(app);
        let _ = std::fs::remove_dir_all(folder);
        for text in [
            UNAVAILABLE,
            "Enter a name for the new profile.",
            "This player is already in the roster.",
        ] {
            let german = rsing_ui::i18n::translate(rsing_library::Language::German, text);
            assert_ne!(german, text);
        }
    }
    #[test]
    fn reverse_tab_and_stats_filter_return_work_without_mouse() {
        let mut app = app();
        app.game.state = AppState::PlayerSelect;
        app.modifiers = ModifiersState::SHIFT;
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.player_select.focus, app.player_select.start_focus() + 1);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SingMenu);
        app.modifiers = ModifiersState::empty();
        let p = Person::named("Filter player".into());
        app.statistics.write(Write::Profile(p.clone()));
        drain(&mut app);
        app.open_stats();
        app.key_down(KeyCode::F2, None);
        await_profiles(&mut app);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Stats);
        assert_eq!(app.statistics.ui.query.player, p.id.unwrap());
        app.key_down(KeyCode::F2, None);
        await_profiles(&mut app);
        app.modifiers = ModifiersState::SHIFT;
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.profile_cursor, 54); // Back
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.statistics.profile_cursor, 51); // All, no creation in filters.
        app.modifiers = ModifiersState::empty();
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Stats);
        assert!(app.statistics.ui.query.player.is_empty());
    }
    #[test]
    fn reactivated_duplicate_slot_is_reported_in_setup_before_start() {
        let mut app = app();
        app.game.state = AppState::PlayerSelect;
        app.player_select.num_players = 2;
        app.player_select.names[..2].clone_from_slice(&["Alex".into(), "Alex".into()]);
        app.player_select.profile_ids[..2]
            .clone_from_slice(&[Some("same".into()), Some("same".into())]);
        app.player_select.focus = app.player_select.start_focus();
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        assert_eq!(app.player_select.focus, 1);
        assert!(app.statistics.notice.is_some());
        app.key_down(KeyCode::Enter, None);
        await_profiles(&mut app);
        app.key_down(KeyCode::Tab, None); // Guest after New on an empty grid.
        app.key_down(KeyCode::Enter, None);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SongSelect);
    }
    #[test]
    fn right_moves_from_count_to_sing_and_back_without_changing_count() {
        let mut app = app();
        app.game.state = AppState::PlayerSelect;
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.player_select.focus, 1); // Count
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.player_select.focus, 2); // Sing
        assert_eq!(app.player_select.num_players, 1);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.player_select.focus, 3); // Back
        app.key_down(KeyCode::ArrowLeft, None);
        app.key_down(KeyCode::ArrowLeft, None);
        app.key_down(KeyCode::Enter, None);
        assert!(app.player_select.adjusting);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.player_select.num_players, 2);
        assert_eq!(app.player_select.focus, 2); // Count follows the changed roster.
        app.key_down(KeyCode::Escape, None);
        assert!(!app.player_select.adjusting);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.player_select.focus, app.player_select.start_focus());
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SongSelect);
    }
    #[test]
    fn challenge_arrows_follow_visible_controls_and_finish_numeric_editing() {
        let mut app = app();
        app.game.state = AppState::ChallengeSetup;
        app.challenge_setup = rsing_ui::challenge::Setup::new(&["Alex".into(), "Sam".into()]);
        app.key_down(KeyCode::ArrowUp, None);
        assert_eq!(app.challenge_setup.players.focus, 2); // Alex -> Count above.
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.challenge_setup.players.focus, 0);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.challenge_setup.players.focus, 1);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.challenge_setup.players.focus, 4); // Sam -> Start below.
        app.key_down(KeyCode::ArrowUp, None);
        assert_eq!(app.challenge_setup.players.focus, 1);
        app.key_down(KeyCode::ArrowUp, None);
        app.key_down(KeyCode::ArrowUp, None);
        app.key_down(KeyCode::Enter, None);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.challenge_setup.players.num_players, 3);
        assert!(app.challenge_setup.players.adjusting);
        app.key_down(KeyCode::ArrowDown, None);
        assert!(!app.challenge_setup.players.adjusting);
        assert_eq!(app.challenge_setup.players.focus, 0);
        assert_eq!(app.game.state, AppState::ChallengeSetup);
    }

    #[test]
    fn horizontal_setup_focus_stays_in_visible_rows() {
        let mut players = rsing_ui::PlayerSelectState::new(&["A".into(), "B".into(), "C".into()]);
        players.navigate_direction(rsing_ui::navigation::Direction::Right);
        assert_eq!(players.focus, 1);
        players.navigate_direction(rsing_ui::navigation::Direction::Right);
        assert_eq!(players.focus, 1);
        players.focus = 2;
        players.navigate_direction(rsing_ui::navigation::Direction::Right);
        assert_eq!(players.focus, 1); // The nearest diagonal fills the missing grid cell.
        let mut setup = rsing_ui::challenge::Setup::new(&vec!["Guest".into(); 9]);
        setup
            .players
            .navigate_direction(rsing_ui::navigation::Direction::Right);
        assert_eq!(setup.players.focus, 5);
        setup
            .players
            .navigate_direction(rsing_ui::navigation::Direction::Left);
        assert_eq!(setup.players.focus, 0);
        setup.players.focus = 9;
        setup
            .players
            .navigate_direction(rsing_ui::navigation::Direction::Right);
        assert_eq!(setup.players.focus, 10); // Count -> Rounds
        setup.players.focus = 11;
        setup
            .players
            .navigate_direction(rsing_ui::navigation::Direction::Right);
        assert_eq!(setup.players.focus, 12); // Start -> Back
    }
    fn demo_database() -> Store {
        let mut db = Store::memory().unwrap();
        let people: Vec<_> = ["Alexandra", "Sam", "Kim", "Robin"]
            .iter()
            .map(|n| Person::named(n.to_string()))
            .collect();
        // Some songs are sung again, and everybody has a good and a bad day.
        let songs = [
            ("Dragonlight", "Canti & the Embers"),
            ("Velvet Sunset", "The Paper Tailors"),
            ("Pixel Parade", "Canti & the Embers"),
            ("Dragonlight", "Canti & the Embers"),
            ("Paper Planets", "Orbit Avenue"),
            ("Winter Signal", "Old Ferry Choir"),
            ("Velvet Sunset", "The Paper Tailors"),
            ("Little Lanterns", "Velvet Teapots"),
            ("Dragonlight", "Canti & the Embers"),
            ("Zero Gravity", "The Sleepy Lampposts"),
            ("Pixel Parade", "Canti & the Embers"),
            ("Paper Planets", "Orbit Avenue"),
        ];
        // Some evenings, every one about two weeks after the last.
        let ended = |i: i64| data::now() - 200 + i - (11 - i) / 2 * 15 * 86_400;
        for (i, (title, artist)) in songs.into_iter().enumerate() {
            let i = i as i64;
            let song = rsing_format::parse_song(&format!(
                "#TITLE:{title}\n#ARTIST:{artist}\n#BPM:120\n: 0 4 0 Test\nE\n"
            ));
            db.start(&Start {
                id: format!("s{i}"),
                song,
                category: "Electronic Pop".into(),
                players: people.clone(),
                difficulties: vec!["easy".into(); 4],
                parts: vec![0; 4],
                mode: "sing".into(),
                started: ended(i) - 100,
            })
            .unwrap();
            db.finish(&Finish {
                id: format!("s{i}"),
                ended: ended(i),
                status: "completed".into(),
                difficulties: vec!["easy".into(); 4],
                changed: i == 2,
                scores: (0..4)
                    .map(|n| Score {
                        counted: true,
                        score: 8_940 - n * 610 - (i * 7 + n * 5) % 12 * 170,
                        hit: (18 - n - (i + n) % 4) as usize,
                        scored: 20,
                        streak: (14 - n * 2 - (i + n) % 3) as usize,
                    })
                    .collect(),
                contest: None,
            })
            .unwrap();
        }
        demo_contests(&mut db, &people);
        db
    }
    /// Three contests: one that is over, one that somebody has left, and one that waits for
    /// another day.
    fn demo_contests(db: &mut Store, people: &[Person]) {
        let day = 86_400;
        for (id, kind, days, status, planned, rounds) in [
            (
                "party",
                ContestKind::Teams,
                0,
                data::ContestStatus::Completed,
                3,
                &[[7_640, 6_980], [5_410, 8_120], [8_830, 7_050]][..],
            ),
            (
                "left",
                ContestKind::Single,
                9,
                data::ContestStatus::Aborted,
                6,
                &[[5_020, 3_900]],
            ),
            (
                "paused",
                ContestKind::Single,
                2,
                data::ContestStatus::Paused,
                12,
                &[[4_310, 4_290], [6_100, 7_700]],
            ),
        ] {
            let teams = kind == ContestKind::Teams;
            let ended = data::now() - 20 - days * day;
            let place = |(i, person): (usize, &Person)| data::ContestPlace {
                team: teams.then_some(i % 2),
                holders: vec![data::Holder {
                    since: 0,
                    person: person.clone(),
                }],
            };
            db.contest(&data::ContestStart {
                id: id.into(),
                kind,
                started: ended - 900,
                planned: Some(planned),
                teams: vec![String::new(); if teams { 2 } else { 0 }],
                places: people.iter().enumerate().map(place).collect(),
            })
            .unwrap();
            for (number, scores) in rounds.iter().enumerate() {
                let places = [number * 2 % 4, (number * 2 + 1) % 4];
                let attempt = format!("{id} {number}");
                let ended = ended - 300 * (rounds.len() - 1 - number) as i64;
                db.start(&Start {
                    id: attempt.clone(),
                    song: rsing_format::parse_song(
                        "#TITLE:Zero Gravity\n#ARTIST:The Sleepy Lampposts\n#BPM:120\n: 0 4 0 Test\nE\n",
                    ),
                    category: "Pop".into(),
                    players: places.map(|place| people[place].clone()).to_vec(),
                    difficulties: vec!["hard".into(); 2],
                    parts: vec![0; 2],
                    mode: if teams { "sing" } else { "challenge" }.into(),
                    started: ended - 200,
                })
                .unwrap();
                let singer = |seat: usize| {
                    let won = scores[seat] > scores[1 - seat];
                    data::ContestSinger {
                        place: places[seat],
                        points: scores[seat],
                        beaten: usize::from(won),
                        lost: usize::from(!won),
                        award: usize::from(won) * if teams { 1 } else { 2 },
                        difference: scores[seat] - scores[1 - seat],
                        ..Default::default()
                    }
                };
                db.finish(&Finish {
                    id: attempt,
                    ended,
                    status: "completed".into(),
                    difficulties: vec!["hard".into(); 2],
                    changed: false,
                    scores: scores
                        .map(|score| Score {
                            counted: true,
                            score,
                            hit: (score / 540) as usize,
                            scored: 20,
                            streak: (score / 1_200) as usize,
                        })
                        .to_vec(),
                    contest: Some(data::ContestRound {
                        contest: id.into(),
                        number,
                        mode: "duel".into(),
                        category: "Pop".into(),
                        stage: None,
                        jokers: (!teams).then_some(1),
                        ended,
                        singers: vec![singer(0), singer(1)],
                    }),
                })
                .unwrap();
            }
            let over = status == data::ContestStatus::Completed;
            db.contest_state(&data::ContestState {
                contest: id.into(),
                status,
                at: ended,
                ranks: if over { vec![1, 2, 1, 2] } else { Vec::new() },
                team_ranks: if over { vec![1, 2] } else { Vec::new() },
            })
            .unwrap();
        }
    }
    /// The same evening with two duets.
    /// The same with results of UltraStar.
    fn demo_database_with_imports() -> Store {
        use data::ultrastar::{Found, Preview, SongNames, Source};
        let mut db = demo_database();
        let kim = db.profiles("Kim", 0).unwrap().remove(0);
        let songs = [
            (
                "Dragonlight",
                "Canti & the Embers",
                "KIM",
                8_730,
                1_610_000_000,
            ),
            ("Dragonlight", "Canti & the Embers", "Robin", 7_120, 0),
            ("Paper Planets", "Orbit Avenue", "KIM", 6_480, 1_620_000_000),
            (
                "Zero Gravity",
                "The Sleepy Lampposts",
                "Robin",
                9_010,
                1_630_000_000,
            ),
        ];
        let found = |(title, artist, name, score, clock): (&str, &str, &str, i64, i64)| Found {
            artist: artist.into(),
            title: title.into(),
            track: 0,
            difficulty: "easy",
            name: name.into(),
            score,
            clock,
            repeat: 0,
        };
        let source = Source {
            scores: songs.map(found).into(),
            unusable: 0,
        };
        let mut import = Preview::new(source, &SongNames::default());
        // The songs are in no library, but in the statistics.
        let songs = Query {
            view: View::Songs,
            ..Default::default()
        };
        import.unclear = Vec::new();
        let charts = db.query(&songs).unwrap().rows.into_iter().map(|row| {
            let name = (row.cells[2].text(), row.cells[1].text(), false);
            (name, row.key)
        });
        let people = [("KIM".to_string(), kim)].into();
        db.import(&import.import(people, charts)).unwrap();
        db
    }

    fn demo_database_with_duets() -> Store {
        let mut db = demo_database();
        let profiles = db.profiles("", 0).unwrap();
        let known = |name: &str| profiles.iter().find(|p| p.name == name).unwrap().clone();
        let people = ["Alexandra", "Sam", "Kim"].map(known);
        let rounds = [
            ("d0", "Synthetic duet", [1, 2, 0], "easy", [9100, 7300, 0]),
            (
                "d1",
                "Synthetic duet",
                [2, 1, 2],
                "medium",
                [6200, 8800, 5900],
            ),
            ("d2", "Another duet", [2, 2, 1], "easy", [4100, 5200, 6300]),
        ];
        for (i, (id, title, parts, level, scores)) in rounds.into_iter().enumerate() {
            let count = parts.iter().filter(|part| **part > 0).count();
            let song = rsing_format::parse_song(&format!(
                "#TITLE:{title}\n#ARTIST:Test\n#BPM:120\nP1\n: 0 4 0 One\n- 4\nP2\n: 8 4 2 Two\n- 12\nE\n"
            ));
            db.start(&Start {
                id: id.into(),
                song,
                category: "Pop".into(),
                players: people[..count].to_vec(),
                difficulties: vec![level.into(); count],
                parts: parts[..count].to_vec(),
                mode: "sing".into(),
                started: data::now() - 60 + i as i64,
            })
            .unwrap();
            let score = |score: &i64| Score {
                counted: true,
                score: *score,
                hit: 15,
                scored: 20,
                streak: 8,
            };
            db.finish(&Finish {
                id: id.into(),
                ended: data::now() - 10 + i as i64,
                status: "completed".into(),
                difficulties: vec![level.into(); count],
                changed: false,
                scores: scores[..count].iter().map(score).collect(),
                contest: None,
            })
            .unwrap();
        }
        db
    }
    #[test]
    #[ignore = "manual statistics GPU scenes; set RSING_STATS_SCENES"]
    fn export_stats_scenes() {
        let output =
            PathBuf::from(std::env::var_os("RSING_STATS_SCENES").expect("output directory"));
        std::fs::create_dir_all(&output).unwrap();
        let gpu = rsing_render::create_gpu().expect("GPU required for statistics visual checks");
        let mut renderer = Renderer::new(Gpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        });
        let (solo, duets) = (demo_database(), demo_database_with_duets());
        let imported = demo_database_with_imports();
        let catalog =
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-test-themes"));
        let theme = std::env::var("RSING_SCENE_THEME").unwrap_or("starlight".into());
        for language in rsing_library::Language::ALL {
            if std::env::var("RSING_SCENE_LANGUAGE").is_ok_and(|code| code != language.code()) {
                continue;
            }
            rsing_ui::i18n::set_language(language);
            for (w, h) in super::ACCEPTANCE_RESOLUTIONS {
                for scene in [
                    "overview",
                    "songs",
                    "records",
                    "highscores",
                    "filters",
                    "time-focus",
                    "time-edit",
                    "difficulty-edit",
                    "history",
                    "history-scrolled",
                    "players",
                    "player-scores",
                    "party",
                    "contests",
                    "standings",
                    "empty",
                    "loading",
                    "error",
                    "profiles",
                    "profiles-full",
                    "profiles-empty",
                    "profiles-loading",
                    "profiles-new",
                    "profiles-delete",
                    "profiles-delete-confirm",
                    "profiles-filter",
                    "profiles-error",
                    "home",
                    "duet-overview",
                    "duet-records",
                    "duet-highscores",
                    "duet-history",
                    "ultrastar",
                    "ultrastar-overview",
                    "ultrastar-highscores",
                ] {
                    if std::env::var("RSING_SCENE_FILTER").is_ok_and(|filter| {
                        if filter == "acceptance" {
                            !matches!(
                                scene,
                                "overview"
                                    | "records"
                                    | "filters"
                                    | "time-edit"
                                    | "history"
                                    | "players"
                                    | "player-scores"
                                    | "party"
                                    | "standings"
                                    | "empty"
                                    | "loading"
                                    | "error"
                                    | "profiles"
                                    | "profiles-full"
                                    | "profiles-empty"
                                    | "profiles-loading"
                                    | "profiles-new"
                                    | "profiles-delete-confirm"
                                    | "profiles-error"
                                    | "duet-records"
                                    | "duet-highscores"
                            )
                        } else if filter == "loading-and-errors" {
                            !matches!(
                                scene,
                                "loading" | "error" | "profiles-loading" | "profiles-error"
                            )
                        } else {
                            !scene.starts_with(&filter)
                        }
                    }) {
                        continue;
                    }
                    rsing_render::set_active_palette(catalog.palette_for(&theme, "stats"));
                    let mut ui = rsing_ui::stats::StatsState::default();
                    let db = if scene.starts_with("duet") {
                        &duets
                    } else if scene.starts_with("ultrastar") {
                        ui.imported = true;
                        &imported
                    } else {
                        &solo
                    };
                    ui.query.view = match scene.trim_start_matches("duet-") {
                        "songs" => View::Songs,
                        "records" | "highscores" | "filters" | "time-focus" | "time-edit"
                        | "difficulty-edit" => View::Highscores,
                        "history" | "history-scrolled" => View::History,
                        "players" => View::Players,
                        "player-scores" => View::PlayerScores,
                        "party" => View::Contestants,
                        "contests" => View::Contests,
                        "standings" => View::Standings,
                        "ultrastar" => View::Imported,
                        "ultrastar-highscores" => View::Highscores,
                        _ => View::Overview,
                    };
                    let entry = |view| {
                        let mut entries = rsing_ui::stats::ENTRIES.iter();
                        entries.position(|entry| entry.view == view).unwrap_or(0)
                    };
                    ui.tab = entry(ui.query.view);
                    if scene.ends_with("highscores") {
                        let songs = Query {
                            view: View::Songs,
                            ..Default::default()
                        };
                        // The most sung song, with duets one of them.
                        ui.query.song = db.query(&songs).unwrap().rows[0].key.clone();
                    }
                    if scene == "player-scores" {
                        ui.show(View::Players);
                        ui.query.player = db.profiles("", 0).unwrap()[0].id.clone().unwrap();
                        ui.query.view = View::PlayerScores;
                        ui.detail_label = db.profiles("", 0).unwrap()[0].name.clone();
                    }
                    if matches!(scene, "contests" | "standings") {
                        ui.tab = entry(View::Contestants);
                    }
                    if scene == "standings" {
                        ui.query.contest = "party".into();
                    }
                    if scene == "time-focus" || scene == "time-edit" {
                        ui.focus = 5;
                        ui.days = 2;
                        ui.adjusting = scene == "time-edit";
                    }
                    if scene == "difficulty-edit" {
                        ui.filters_open = true;
                        ui.focus = 3;
                        ui.adjusting = true;
                    }
                    if scene == "filters" {
                        ui.filters_open = true;
                        ui.focus = 3;
                    }
                    ui.page = db.query(&ui.query).unwrap();
                    if scene == "history-scrolled" {
                        ui.scroll(17);
                    }
                    if scene == "loading" {
                        ui.loading = true;
                        ui.waited_ms = 1_000.0;
                    }
                    if scene == "empty" {
                        ui.page.rows.clear();
                        ui.page.total = 0;
                        ui.page.summary.clear();
                        ui.page.highlights.clear();
                        ui.page.charts = Default::default();
                    }
                    if scene == "error" {
                        ui.error = Some("Synthetic storage failure".into());
                    }
                    let mut text = TextRenderer::new();
                    let mut list = DrawList::new();
                    let mut hits = Vec::new();
                    let (wf, hf) = (w as f32, h as f32);
                    rsing_ui::background::draw_background(&mut list, wf, hf, 1250.0);
                    if scene.starts_with("profiles") {
                        let mut stats = Statistics {
                            profiles: db.profiles("", 0).unwrap(),
                            profile_label: numbered("Player {n}", 1),
                            ..Default::default()
                        };
                        if scene == "profiles-full" {
                            stats.profiles = (0..12)
                                .map(|i| {
                                    Person::named(if i == 0 {
                                        "Alexandra-Maria Example".into()
                                    } else {
                                        format!("Synthetic player {i}")
                                    })
                                })
                                .collect();
                            stats.profile_has_next = true;
                        }
                        if scene == "profiles-delete" || scene == "profiles-delete-confirm" {
                            stats.profile_deleting = true;
                            if scene == "profiles-delete-confirm" {
                                stats.profile_delete_target = stats.profiles.first().cloned();
                                stats.profile_cursor = 59;
                            }
                        }
                        if scene == "profiles-new" {
                            stats.profile_creating = true;
                            stats.profile_name = "Alexandra-Maria Example".into();
                            stats.profile_cursor = 56;
                        }
                        if scene == "profiles-empty" || scene == "profiles-error" {
                            stats.profiles.clear();
                            stats.profile_cursor = 50;
                        }
                        if scene == "profiles-loading" {
                            stats.profiles.clear();
                            stats.profile_loading = true;
                            stats.profile_cursor = 50;
                        }
                        if scene == "profiles-error" {
                            stats.profile_error = Some(UNAVAILABLE);
                        }
                        if scene == "profiles-filter" {
                            stats.profile_target = Some(ProfileTarget::Filter);
                            stats.profile_cursor = 51;
                            stats.profile_label = tr("Player").into();
                        }
                        draw_profiles(&stats, &gpu, &mut text, &mut list, wf, hf, &mut hits);
                    } else if scene == "home" {
                        rsing_ui::starlight::menu(
                            &rsing_ui::main_menu(),
                            tr("Up/Down = choose   Enter = select   Esc = quit"),
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut hits,
                        );
                    } else {
                        rsing_ui::stats::draw(&ui, &gpu, &mut text, &mut list, wf, hf, &mut hits);
                    }
                    draw_save_status(
                        if scene == "error" {
                            "F5: retry saving · F6: continue without recording"
                        } else {
                            "Statistics saved"
                        },
                        rsing_render::TEXT_DIM,
                        &gpu,
                        &mut text,
                        &mut list,
                        wf,
                        hf,
                    );
                    for hit in &hits {
                        assert!(
                            hit.rect.x >= 0.0
                                && hit.rect.y >= 0.0
                                && hit.rect.right() <= wf
                                && hit.rect.bottom() <= hf
                        );
                    }
                    let (texture, view) = rsing_render::offscreen_target(&gpu.device, w, h);
                    renderer.render(
                        &mut text.atlas,
                        &Target {
                            view: &view,
                            width: w,
                            height: h,
                        },
                        Some(BG),
                        &list,
                    );
                    super::super::model_test::ModelTest::draw_export_sample(
                        &gpu,
                        &mut renderer,
                        &mut text,
                        &Target {
                            view: &view,
                            width: w,
                            height: h,
                        },
                        if scene.starts_with("profiles") {
                            AppState::Profiles
                        } else {
                            AppState::Stats
                        },
                    );
                    let rgba = rsing_render::readback_rgba8(&gpu, &texture, w, h);
                    assert!(rgba.chunks_exact(4).any(|p| p[0] > 180 && p[1] > 180));
                    rsing_render::save_rgba8_png(
                        &output.join(format!("{}-{scene}-{w}x{h}.png", language.code())),
                        w,
                        h,
                        &rgba,
                    )
                    .unwrap();
                }
            }
        }
    }
}
