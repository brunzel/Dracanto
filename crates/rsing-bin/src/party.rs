//! Team party, and what it shares with a Challenge: options, the choice of
//! modes, and the rules of a round while it is sung.
use super::*;
use rsing_library::stats::{worker::Read, worker::Write, ContestRound, Person};
use rsing_ui::contest::{self, Options, Source};
use rsing_ui::party::{Control, Party, RoundFocus, Setup};
use rsing_ui::party_screen::{self, OptionRow, Page, Target};
use rsing_ui::rules::{self, Mode, Progress, Referee, Verdict};
use rsing_ui::rules_screen::{mode_controls, ModeTarget};
use rsing_ui::silence::Silence;
use rsing_ui::song_model::SongModel;

/// How long the winners stay at least.
const FINALE_MS: f64 = 800.0;
const NO_SONGS: &str = "No songs available in this category.";
const NO_OTHER_SONG: &str = "There is no other song to draw. You keep the joker.";
const BROKEN_SONG: &str = "This song can't be played. Draw another one without a joker.";
const BROKEN_MEDLEY: &str = "Medley unavailable. Choose another song or retry.";
pub(super) const NO_AUDIO: &str = "Audio unavailable. Retry or use a joker.";

/// Everything about contests that is not in the Challenge itself.
pub(super) struct Contest {
    pub page: Page,
    pub setup: Setup,
    pub party: Option<Party>,
    /// Profiles of `party.names`.
    people: Vec<Person>,
    /// Songs of the next contest; the other options are in the settings.
    source: Source,
    /// The options and the modes belong to a party and not to a Challenge.
    pub for_party: bool,
    option: OptionRow,
    mode: ModeTarget,
    /// Songs of the source that suit a medley, counted when the list of modes opens.
    medley_songs: usize,
    /// The list of modes was opened from the settings.
    from_settings: bool,
    pub notice: Option<&'static str>,
    /// Judges the song that is sung.
    referee: Option<Referee>,
    /// Where the song has no sound, in the modes Music Off.
    pub silence: Silence,
    /// The next line of every singer that is not finished yet.
    judged: Vec<usize>,
    /// A bar was full in Pitch Perfect, and nobody has heard it yet.
    rings: bool,
    /// The round that has just ended, for the statistics.
    last: Option<Verdict>,
    averages_request: u64,
}

impl Contest {
    pub fn new(settings: &rsing_library::Settings) -> Self {
        Self {
            page: Page::Setup,
            setup: Setup::new(
                &settings.party_player_names,
                &settings.party_player_ids,
                &settings.party_teams,
                settings.party_rounds,
            ),
            party: None,
            people: Vec::new(),
            source: Source::All,
            for_party: true,
            option: OptionRow::default(),
            mode: ModeTarget::Mode(0),
            medley_songs: usize::MAX,
            from_settings: false,
            notice: None,
            referee: None,
            silence: Silence::default(),
            judged: Vec::new(),
            rings: false,
            last: None,
            averages_request: 0,
        }
    }

    /// The song of the round on the page, if it is the only one.
    fn drawn_song(&self) -> Option<usize> {
        let round = self.party.as_ref().and_then(Party::current)?;
        let song = round.songs.drawn.last().copied();
        song.filter(|_| self.page == Page::Round && round.mode.medley().is_none())
    }

    pub fn referee(&self) -> Option<&Referee> {
        self.referee.as_ref()
    }

    /// The bell of Pitch Perfect is due, once for every hit.
    pub fn take_bell(&mut self) -> bool {
        std::mem::take(&mut self.rings)
    }

    /// The most points that everybody can still reach. Nobody knows them where
    /// the rules of the round change the points. Whoever is out gets no more.
    pub fn attainable(&self, engine: &rsing_ui::GameplayEngine) -> Vec<i64> {
        let Some(referee) = &self.referee else {
            return engine.attainable_scores();
        };
        if referee.changes_scores() {
            return Vec::new();
        }
        let singers = referee.contestants().iter();
        let open = singers.zip(engine.attainable_scores());
        open.map(|(singer, most)| if singer.out { singer.points() } else { most })
            .collect()
    }

    /// Judge what was sung since the last frame. `scores` become the points
    /// that count. True once the song is decided before its end.
    pub fn judge(
        &mut self,
        session: &mut GameplaySession,
        now_ms: f64,
        scores: &mut Vec<i64>,
        running: bool,
    ) -> bool {
        let Some(referee) = &mut self.referee else {
            return false;
        };
        if running {
            let mut lines = Vec::new();
            for singer in 0..scores.len().min(self.judged.len()) {
                let count = session.voice(singer).song.lines.len();
                while self.judged[singer] < count {
                    match session.engine.line_progress(singer, self.judged[singer]) {
                        Some(line) if !line.finished => break,
                        Some(line) => lines.push((singer, line.earned)),
                        // Nobody can score in this line.
                        None => {}
                    }
                    self.judged[singer] += 1;
                }
            }
            let hits = |referee: &Referee| -> u32 {
                let counts = referee.mode() == Mode::PitchPerfect;
                let singers = referee.contestants().iter().filter(|_| counts);
                singers.map(|singer| singer.marks).sum()
            };
            let before = hits(referee);
            referee.update(Progress {
                now_ms,
                scores,
                lines: &lines,
            });
            self.rings |= hits(referee) > before;
            if let Some(party) = &self.party {
                for (team, name) in session.names.iter_mut().enumerate() {
                    if let Some((turn, _)) = referee.turn(team) {
                        name.clone_from(&party.names[party.member_at(team, turn)]);
                    }
                }
            }
        }
        session.show.set_inked(referee.inked());
        *scores = referee.points();
        referee.ended()
    }

    /// Team Singing: who gets the microphone next.
    pub fn next_singers(&self) -> Vec<Option<(String, usize)>> {
        let (Some(referee), Some(party)) = (&self.referee, &self.party) else {
            return Vec::new();
        };
        let next = |team| {
            let (turn, lines) = referee.turn(team)?.1?;
            Some((party.names[party.member_at(team, turn)].clone(), lines))
        };
        (0..party.teams.len()).map(next).collect()
    }

    /// Somebody has sung a line of this song.
    fn begun(&self) -> bool {
        self.judged.iter().any(|line| *line > 0)
    }
}

/// Another value in a ring of choices.
fn cycled<T: PartialEq + Clone>(choices: &[T], current: &T, delta: i32) -> Option<T> {
    let at = choices.iter().position(|c| c == current).unwrap_or(0) as i32;
    let next = (at + delta).rem_euclid(choices.len().max(1) as i32) as usize;
    choices.get(next).cloned()
}

/// Why the players got no song, if somebody was allowed to ask for one.
pub(super) fn draw_notice(pool: &[usize], refused: bool) -> Option<&'static str> {
    if pool.is_empty() {
        return Some(NO_SONGS);
    }
    refused.then_some(NO_OTHER_SONG)
}

impl App {
    /// A Challenge or a party is running.
    pub(super) fn in_contest(&self) -> bool {
        self.challenge.is_some() || self.contest.party.is_some()
    }

    /// The playlists of the library: name and songs, as places in the library.
    fn playlists(&self) -> Vec<(String, Vec<usize>)> {
        self.listed_songs()
    }

    fn contest_sources(&self) -> Vec<Source> {
        contest::sources(&self.game.library, self.playlists())
    }

    /// The options of the next contest. A folder or playlist that is gone gives
    /// way to all songs.
    pub(super) fn contest_options(&self, party: bool) -> Options {
        let source = match &self.contest.source {
            Source::Playlist { name: chosen, .. } => {
                let mut playlists = self.playlists().into_iter();
                let found = playlists.find(|(name, _)| name == chosen);
                found.map(|(name, songs)| Source::Playlist { name, songs })
            }
            source => {
                let gone = source.pool(&self.game.library, None).is_empty();
                (!gone).then(|| source.clone())
            }
        };
        Options {
            source: source.unwrap_or_default(),
            ..Options::from_settings(&self.settings, party)
        }
    }

    /// The options for the pages, in every frame. They show only the name of the
    /// source, so nobody has to look for its songs.
    pub(super) fn shown_contest_options(&self) -> Options {
        Options {
            source: self.contest.source.clone(),
            ..Options::from_settings(&self.settings, self.contest.for_party)
        }
    }

    /// Playlists or songs may have changed since the source was chosen.
    pub(super) fn renew_contest_source(&mut self) {
        self.contest.source = self.contest_options(self.contest.for_party).source;
        self.count_medley_songs();
    }

    /// Main menu: who sings in which team.
    pub(super) fn open_party(&mut self) {
        self.medley.enabled = false;
        self.medley.cancel();
        self.challenge = None;
        self.song_select = rsing_ui::SongSelectState::for_challenge(&self.game.library);
        self.contest.for_party = true;
        self.renew_contest_source();
        self.contest.notice = None;
        self.contest.page = Page::Setup;
        self.contest.setup.set_focus(Control::Start);
        self.game.state = AppState::Party;
    }

    /// The options of a Challenge or a party, from its setup page.
    pub(super) fn open_contest_options(&mut self, party: bool) {
        self.contest.for_party = party;
        self.renew_contest_source();
        self.contest.option = party_screen::option_rows()[0].0;
        self.contest.page = Page::Options;
        self.game.state = AppState::Party;
    }

    pub(super) fn open_mode_list(&mut self, from_settings: bool) {
        self.contest.from_settings = from_settings;
        self.contest.mode = ModeTarget::Mode(0);
        self.contest.page = Page::Modes;
        self.game.state = AppState::Party;
        self.count_medley_songs();
    }

    /// Too few of them lock the medleys in the list of modes.
    fn count_medley_songs(&mut self) {
        let options = self.contest_options(self.contest.for_party);
        let library = &self.game.library;
        let songs = options
            .source
            .medley_pool(library, None, options.medley_tagged);
        // Nobody knows the songs before they are read.
        let reading = library.is_empty() && self.library_reading.is_some();
        self.contest.medley_songs = if reading { usize::MAX } else { songs.len() };
    }

    fn close_contest_options(&mut self) {
        self.contest.page = Page::Setup;
        self.game.state = if self.contest.for_party {
            AppState::Party
        } else {
            AppState::ChallengeSetup
        };
    }

    fn close_mode_list(&mut self) {
        if self.contest.from_settings {
            self.contest.page = Page::Setup;
            self.game.state = AppState::Settings;
        } else {
            self.contest.page = Page::Options;
        }
    }

    pub(super) fn party_key(&mut self, key: KeyCode) {
        if self.game.state == AppState::ConfirmPartyExit {
            match self.confirm_choice(key) {
                Some(rsing_ui::ConfirmChoice::Abort) => self.leave_party(),
                Some(rsing_ui::ConfirmChoice::Resume) => self.game.state = AppState::Party,
                _ => {}
            }
            return;
        }
        use rsing_ui::navigation::Direction;
        let direction = match key {
            KeyCode::ArrowUp => Some(Direction::Up),
            KeyCode::ArrowDown => Some(Direction::Down),
            KeyCode::ArrowLeft => Some(Direction::Left),
            KeyCode::ArrowRight => Some(Direction::Right),
            _ => None,
        };
        let turn = if self.modifiers.shift_key() { -1 } else { 1 };
        let enter = matches!(key, KeyCode::Enter | KeyCode::NumpadEnter);
        let page = &mut self.contest;
        match page.page {
            Page::Setup => self.party_setup_key(key),
            Page::Options => {
                let rows = party_screen::option_rows();
                match (key, direction) {
                    (KeyCode::Escape | KeyCode::Backspace, _) => self.close_contest_options(),
                    (KeyCode::Tab, _) => {
                        page.option = party_screen::turn(&rows, page.option, turn);
                    }
                    (_, Some(Direction::Left)) => self.change_contest_option(-1),
                    (_, Some(Direction::Right)) => self.change_contest_option(1),
                    (_, Some(direction)) => {
                        page.option = party_screen::step(&rows, page.option, direction);
                    }
                    _ if enter => self.press_contest_option(),
                    _ => {}
                }
            }
            Page::Modes => match (key, direction) {
                (KeyCode::Escape | KeyCode::Backspace, _) => self.close_mode_list(),
                (KeyCode::Tab, _) => {
                    page.mode = party_screen::turn(&mode_controls(), page.mode, turn);
                }
                (_, Some(direction)) => page.mode = party_screen::move_mode(page.mode, direction),
                (KeyCode::Space, _) => self.press_mode(),
                _ if enter => self.press_mode(),
                _ => {}
            },
            Page::Round => match (key, direction) {
                (KeyCode::Escape, _) => self.show_party_table(),
                (KeyCode::Tab, _) => {
                    if let Some(party) = &mut page.party {
                        party.navigate(turn);
                    }
                }
                (_, Some(direction)) => {
                    if let Some(party) = &mut page.party {
                        party.navigate_direction(direction);
                    }
                }
                (KeyCode::KeyR, _) => self.draw_party_song(None),
                (KeyCode::Digit1 | KeyCode::Numpad1, _) => self.draw_party_song(Some(0)),
                (KeyCode::Digit2 | KeyCode::Numpad2, _) => self.draw_party_song(Some(1)),
                (KeyCode::Digit3 | KeyCode::Numpad3, _) => self.draw_party_song(Some(2)),
                _ if enter => self.press_party_round(),
                _ => {}
            },
            Page::Table => {
                let finished = page.party.as_ref().is_none_or(Party::finished);
                match key {
                    KeyCode::Escape if !finished => {
                        self.open_confirmation(AppState::ConfirmPartyExit);
                    }
                    _ if enter && !finished => {
                        page.page = Page::Round;
                        if let Some(party) = &mut page.party {
                            party.focus = RoundFocus::Primary;
                            party.presentation_ms = 0.0;
                        }
                    }
                    // A second press after the last song must not close the
                    // page before anybody has seen the winners.
                    _ if enter || key == KeyCode::Escape => {
                        let shown = page.party.as_ref().map_or(FINALE_MS, |p| p.presentation_ms);
                        if shown >= FINALE_MS {
                            self.leave_party();
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// A click on one of the pages.
    pub(super) fn party_click(&mut self, target: Target) {
        let contest = &mut self.contest;
        match target {
            Target::ChallengeOptions => self.open_contest_options(false),
            Target::Setup(control) => {
                contest.setup.players.adjusting = false;
                contest.setup.set_focus(control);
                self.press_party_setup();
            }
            Target::Change(control, delta) => {
                contest.setup.players.adjusting = false;
                contest.setup.set_focus(control);
                self.change_party_setup(delta);
            }
            Target::Option(row) => {
                contest.option = row;
                // Values change with the arrows; a slip changes nothing.
                if matches!(row, OptionRow::Modes | OptionRow::Back) {
                    self.press_contest_option();
                }
            }
            Target::ChangeOption(row, delta) => {
                contest.option = row;
                self.change_contest_option(delta);
            }
            Target::Mode(target) => {
                contest.mode = target;
                self.press_mode();
            }
            Target::Round(focus) => {
                if let Some(party) = &mut contest.party {
                    party.focus = focus;
                }
                self.press_party_round();
            }
            Target::Continue => self.party_key(KeyCode::Enter),
        }
    }

    pub(super) fn party_wheel(&mut self, steps: i32) {
        let contest = &mut self.contest;
        match contest.page {
            Page::Setup => {
                contest.setup.players.adjusting = false;
                contest.setup.navigate(steps);
            }
            Page::Options => {
                let rows = party_screen::option_rows();
                contest.option = party_screen::turn(&rows, contest.option, steps);
            }
            Page::Modes => {
                contest.mode = party_screen::turn(&mode_controls(), contest.mode, steps);
            }
            Page::Round => {
                if let Some(party) = &mut contest.party {
                    party.navigate(steps);
                }
            }
            Page::Table => {}
        }
    }

    fn party_setup_key(&mut self, key: KeyCode) {
        use rsing_ui::navigation::Direction;
        let backwards = self.modifiers.shift_key();
        let setup = &mut self.contest.setup;
        if setup.players.adjusting {
            match key {
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape => {
                    setup.players.adjusting = false;
                    return;
                }
                KeyCode::ArrowLeft => return self.change_party_setup(-1),
                KeyCode::ArrowRight => return self.change_party_setup(1),
                _ => {}
            }
        }
        setup.players.adjusting = false;
        match key {
            KeyCode::Escape => self.game.state = AppState::MainMenu,
            KeyCode::Tab => setup.navigate(if backwards { -1 } else { 1 }),
            KeyCode::ArrowUp => setup.navigate_direction(Direction::Up),
            KeyCode::ArrowDown => setup.navigate_direction(Direction::Down),
            KeyCode::ArrowLeft => setup.navigate_direction(Direction::Left),
            KeyCode::ArrowRight => setup.navigate_direction(Direction::Right),
            KeyCode::Enter | KeyCode::NumpadEnter => self.press_party_setup(),
            _ => {}
        }
    }

    fn press_party_setup(&mut self) {
        let setup = &mut self.contest.setup;
        match setup.focus() {
            Control::Teams | Control::Rounds | Control::Size(_) => setup.players.adjusting = true,
            Control::Shuffle => {
                let seed = self.party_seed();
                self.contest.setup.shuffle(seed);
                self.save_setup_profiles();
            }
            Control::Player(i) => {
                setup.set_focus(Control::Player(i));
                self.open_profiles();
            }
            Control::Options => self.open_contest_options(true),
            Control::Back => self.game.state = AppState::MainMenu,
            Control::Start => self.start_party(),
        }
    }

    fn change_party_setup(&mut self, delta: i32) {
        let setup = &mut self.contest.setup;
        match setup.focus() {
            Control::Teams => setup.change_teams(delta),
            Control::Rounds => setup.change_rounds(delta),
            Control::Size(team) => setup.change_size(team, delta),
            _ => return,
        }
        self.save_setup_profiles();
    }

    /// Keep the teams of the setup page for the next evening.
    pub(super) fn save_party_setup(&mut self) {
        let setup = &self.contest.setup;
        let count = setup.players.num_players;
        self.settings.party_player_names = setup.players.names[..count].to_vec();
        self.settings.party_player_ids = setup.players.profile_ids[..count].to_vec();
        self.settings.party_teams = setup.sizes.iter().map(|size| *size as i64).collect();
        self.settings.party_rounds = setup.rounds as i64;
    }

    fn party_seed(&mut self) -> u64 {
        (self.next_random() * (1u64 << 40) as f64) as u64
    }

    fn press_contest_option(&mut self) {
        match self.contest.option {
            OptionRow::Modes => self.open_mode_list(false),
            OptionRow::Back => self.close_contest_options(),
            _ => self.change_contest_option(1),
        }
    }

    fn change_contest_option(&mut self, delta: i32) {
        match self.contest.option {
            OptionRow::Handicap => self.settings.contest_handicap ^= true,
            OptionRow::Difficulty => {
                let current = self.settings.difficulty.as_str();
                let levels = rsing_library::DIFFICULTIES;
                if let Some(level) = cycled(&levels, &current, delta) {
                    self.settings.difficulty = level.to_string();
                }
            }
            OptionRow::Songs => {
                let current = self.contest_options(self.contest.for_party).source;
                if let Some(source) = cycled(&self.contest_sources(), &current, delta) {
                    self.contest.source = source;
                }
            }
            OptionRow::Modes | OptionRow::Back => return,
        }
        self.save_settings();
    }

    fn press_mode(&mut self) {
        let party = self.contest.for_party;
        let mut modes = contest::selected_modes(&self.settings, party);
        match self.contest.mode {
            // The page tells the reason.
            ModeTarget::Mode(i)
                if Mode::ALL[i]
                    .songs_needed(self.contest.medley_songs)
                    .is_some() =>
            {
                return;
            }
            ModeTarget::Mode(i) => contest::toggle_mode(&mut modes, Mode::ALL[i]),
            ModeTarget::Standard => modes = Mode::standard_selection(),
            ModeTarget::All => modes = Mode::ALL.to_vec(),
            ModeTarget::None => modes.clear(),
            ModeTarget::Back => return self.close_mode_list(),
        }
        contest::save_modes(&mut self.settings, party, &modes);
        self.save_settings();
    }

    fn start_party(&mut self) {
        let options = self.contest_options(true);
        let library = &self.game.library;
        self.contest.notice = None;
        if options.source.pool(library, None).is_empty() {
            self.contest.notice = Some(NO_SONGS);
            return;
        }
        let tagged = options.medley_tagged;
        let medley_songs = options.source.medley_pool(library, None, tagged).len();
        if !self.resolve_roster() {
            if self.statistics.notice == Some(stats::TWICE) {
                let place = self.contest.setup.players.focus;
                self.contest.setup.set_focus(Control::Player(place));
            }
            return;
        }
        self.save_setup_profiles();
        let seed = self.party_seed();
        let setup = &self.contest.setup;
        let people = self.statistics.roster.clone();
        let names = people.iter().map(|person| person.name.clone()).collect();
        let party = Party::new(
            names,
            setup.teams(),
            setup.rounds,
            seed,
            options,
            medley_songs,
        );
        if party.is_none() {
            return;
        }
        self.contest.people = people;
        self.contest.party = party;
        self.contest.page = Page::Round;
        self.request_averages();
    }

    fn show_party_table(&mut self) {
        self.contest.page = Page::Table;
        if let Some(party) = &mut self.contest.party {
            party.presentation_ms = 0.0;
        }
    }

    fn press_party_round(&mut self) {
        let Some(party) = &self.contest.party else {
            return;
        };
        match party.focus {
            RoundFocus::Table => self.show_party_table(),
            RoundFocus::Joker(team) => self.draw_party_song(Some(team)),
            RoundFocus::Primary if !party.ready() => self.draw_party_song(None),
            RoundFocus::Primary => self.start_party_round(),
        }
    }

    fn draw_party_song(&mut self, team: Option<usize>) {
        let random = self.next_random();
        let library = &self.game.library;
        let Some(party) = &mut self.contest.party else {
            return;
        };
        let medley = party.current().is_some_and(|r| r.mode.medley().is_some());
        let source = &party.options.source;
        let pool = if medley {
            source.medley_pool(library, None, party.options.medley_tagged)
        } else {
            source.pool(library, None)
        };
        let refused = party.may_draw(team) && !party.draw_song(&pool, random, team);
        self.contest.notice = draw_notice(&pool, refused);
    }

    fn start_party_round(&mut self) {
        let Some(party) = &mut self.contest.party else {
            return;
        };
        let Some(round) = party.current().cloned() else {
            return;
        };
        let names = round.singers.iter().map(|&m| party.names[m].clone());
        let names: Vec<_> = names.collect();
        let songs = match round.mode.medley() {
            Some(_) => {
                let (options, library) = (&party.options, &self.game.library);
                let tagged = options.medley_tagged;
                let pool = options.source.medley_pool(library, None, tagged);
                party.medley_songs(&pool)
            }
            None => round.songs.drawn,
        };
        self.start_contest_round(names, songs, round.mode);
    }

    /// Count the songs of a round in: one, or the excerpts of a medley.
    pub(super) fn start_contest_round(
        &mut self,
        names: Vec<String>,
        songs: Vec<usize>,
        mode: Mode,
    ) {
        self.contest.referee = None;
        self.contest.last = None;
        self.contest.notice = None;
        self.challenge_error = None;
        self.medley.enabled = mode.medley().is_some();
        self.game.confirm_players(names);
        if self.medley.enabled {
            self.start_medley_round(songs);
        } else if let Some(song) = songs.last() {
            self.game.select_song(*song);
        }
    }

    /// Mode, singers and chance of the round that is sung.
    pub(super) fn round_rules(&self) -> Option<(Mode, Vec<rules::Entrant>, u64)> {
        if let Some(challenge) = &self.challenge {
            let mode = challenge.current()?.mode;
            return Some((mode, challenge.entrants(), challenge.round_seed()));
        }
        let party = self.contest.party.as_ref()?;
        Some((party.current()?.mode, party.entrants(), party.round_seed()))
    }

    /// The mode of the round that is sung or comes next.
    pub(super) fn round_mode(&self) -> Option<Mode> {
        if let Some(challenge) = &self.challenge {
            return challenge.current().map(|round| round.mode);
        }
        let party = self.contest.party.as_ref();
        party.and_then(Party::current).map(|round| round.mode)
    }

    /// Everybody needs an own note sheet where ink covers only one of them.
    pub(super) fn sheet_mode(&self) -> rsing_library::SheetMode {
        match self.round_mode() {
            Some(mode) if mode.inks_leader() => rsing_library::SheetMode::Own,
            _ => self.settings.sheet_mode,
        }
    }

    /// Somebody has to judge the song that begins. `model` is the voice of all singers.
    pub(super) fn appoint_referee(
        &mut self,
        engine: &rsing_ui::GameplayEngine,
        model: &SongModel,
        show: &mut rsing_ui::show::Show,
    ) {
        self.contest.judged.clear();
        self.contest.silence = Silence::default();
        self.contest.referee = None;
        if let Some((mode, entrants, seed)) = self.round_rules() {
            let lines = model.lines.iter().enumerate();
            let scored = lines.filter(|(i, _)| engine.line_progress(0, *i).is_some());
            let sung: Vec<_> = scored.map(|(_, l)| [l.start_ms, l.end_ms]).collect();
            self.contest.judged = vec![0; entrants.len()];
            let mut referee = Referee::new(mode, &entrants, sung.len(), seed);
            // The excerpts of a medley are one round.
            let excerpt = if self.medley.enabled {
                referee = referee.after(self.medley.totals.iter().map(|row| row.score));
                self.medley.played as u64
            } else {
                0
            };
            if mode.stops_music() {
                let share = self.settings.music_off_share;
                self.contest.silence = Silence::draw(&sung, share, seed ^ (excerpt << 32));
            }
            self.contest.referee = Some(referee);
        }
        show.start_inked(self.contest.referee.as_ref().and_then(Referee::inked));
    }

    /// The song of a round is over: who has won it?
    pub(super) fn finish_contest_round(&mut self) {
        let mut scores: Vec<_> = self.results.iter().map(|row| row.score).collect();
        // Every excerpt of a medley had its own points; their average is judged.
        let referee = self.contest.referee.take().filter(|_| !self.medley.enabled);
        let new =
            |(mode, entrants, seed): (Mode, Vec<_>, u64)| Referee::new(mode, &entrants, 0, seed);
        let Some(mut referee) = referee.or_else(|| self.round_rules().map(new)) else {
            return;
        };
        scores.resize(referee.contestants().len(), 0);
        referee.update(Progress {
            now_ms: 0.0,
            scores: &scores,
            lines: &[],
        });
        self.record_verdict(referee.verdict());
    }

    /// A round that somebody left counts with the points up to then, if the
    /// options say so and somebody has sung.
    pub(super) fn abandoned_round_counts(&mut self) -> bool {
        let challenge = self.challenge.as_ref().map(|c| c.options.aborted_counts);
        let party = self.contest.party.as_ref();
        let party = party.map(|p| p.options.aborted_counts);
        let counts = challenge.or(party).unwrap_or(false) && self.contest.begun();
        let Some(referee) = self.contest.referee.take().filter(|_| counts) else {
            return false;
        };
        let verdict = Verdict {
            // Half a song is no result of a song.
            unchanged: false,
            ..referee.verdict()
        };
        self.record_verdict(verdict);
        true
    }

    fn record_verdict(&mut self, verdict: Verdict) {
        self.contest.last = Some(verdict.clone());
        if let Some(challenge) = &mut self.challenge {
            challenge.record_verdict(challenge.completed, verdict);
            self.game.state = AppState::ChallengeTable;
        } else if let Some(party) = &mut self.contest.party {
            party.record(party.completed, verdict);
            self.contest.page = Page::Table;
            self.game.state = AppState::Party;
        }
    }

    /// The last excerpt of a medley in a contest was sung.
    pub(super) fn finish_contest_medley(&mut self) {
        self.finish_contest_round();
        self.medley.enabled = false;
        let Some(challenge) = self.challenge.as_ref().filter(|c| c.finished()) else {
            return;
        };
        // The statistics keep only the other rounds. The winner is known now.
        let ranks = (0..challenge.standings.len()).map(|i| challenge.rank(i));
        let ranks = ranks.collect();
        if let Some(tournament) = &self.statistics.tournament {
            let id = tournament.id.clone();
            self.statistics.write(Write::Ranks(id, ranks));
        }
    }

    /// A medley cannot go on: back to the page where it was started. In a
    /// contest a `broken` song is drawn again. `failed` says why on that page.
    pub(super) fn leave_medley(&mut self, broken: Option<usize>, failed: bool) {
        self.medley.cancel();
        if self.return_to_open_mic() {
            self.medley.enabled = false;
            let error = self.medley.error.take().filter(|_| failed);
            self.open_mic.page.notice = error;
            return;
        }
        if !self.in_contest() {
            self.game.state = AppState::Medley;
            if self.medley.end_quick() {
                self.game.state = AppState::SongSelect;
                if let Some(error) = self.medley.error.take().filter(|_| failed) {
                    self.tools.say(rsing_ui::i18n::tr(error).into(), true);
                }
            }
            return;
        }
        self.medley.enabled = false;
        self.contest.referee = None;
        if broken.is_some() {
            if let Some(challenge) = &mut self.challenge {
                challenge.discard_excerpt(broken);
            } else if let Some(party) = &mut self.contest.party {
                party.discard_song(broken);
            }
        }
        self.contest_problem(BROKEN_MEDLEY, failed);
    }

    /// Back on the page of the round, with a reason.
    pub(super) fn contest_problem(&mut self, reason: &'static str, shown: bool) {
        let reason = shown.then_some(reason);
        if self.challenge.is_some() {
            self.challenge_error = reason;
            self.game.state = AppState::ChallengeRound;
        } else {
            self.contest.notice = reason;
            self.contest.page = Page::Round;
            self.game.state = AppState::Party;
        }
    }

    /// The drawn song of a party cannot be played.
    pub(super) fn discard_party_song(&mut self) {
        let song = self.game.session.song_index;
        if let Some(party) = &mut self.contest.party {
            party.discard_song(song);
        }
        self.contest.notice = Some(BROKEN_SONG);
        self.contest.page = Page::Round;
    }

    fn leave_party(&mut self) {
        self.contest.party = None;
        self.contest.referee = None;
        self.contest.notice = None;
        self.contest.page = Page::Setup;
        self.game.session = Default::default();
        self.game.players = Default::default();
        self.game.state = AppState::MainMenu;
    }

    /// Who sings the round of a party, for the statistics.
    pub(super) fn party_singers(&self) -> Option<Vec<Person>> {
        let party = self.contest.party.as_ref()?;
        let singers = party.current()?.singers.iter();
        Some(singers.map(|&m| self.contest.people[m].clone()).collect())
    }

    /// The round that has just ended, for the statistics, and whether its
    /// scores are those of a whole normal song.
    pub(super) fn contest_record(&self) -> (Option<ContestRound>, bool) {
        let last = self.contest.last.as_ref();
        let Some(verdict) = last.filter(|_| self.in_contest()) else {
            return (None, true);
        };
        let party = self.contest.party.is_some();
        if verdict.mode == Mode::Duel && verdict.unchanged && !party {
            return (None, true);
        }
        // The same winners as in the table.
        let challenge = self.challenge.as_ref().map(|c| &c.options);
        let options = challenge.or(self.contest.party.as_ref().map(|p| &p.options));
        let won = if options.is_some_and(|options| options.points_by_score) {
            let best = verdict.scores.iter().max();
            let scores = verdict.scores.iter();
            scores.map(|score| Some(score) == best).collect()
        } else {
            verdict.winners.clone()
        };
        let round = ContestRound {
            contest: if party { "party" } else { "challenge" }.into(),
            mode: verdict.mode.code().into(),
            points: verdict.scores.clone(),
            won,
            marks: verdict.marks.clone(),
        };
        (Some(round), verdict.unchanged)
    }

    /// Ask for the latest results of everybody, for the handicap.
    pub(super) fn request_averages(&mut self) {
        let Some(people) = self.contest_people() else {
            return;
        };
        let players = people.into_iter().map(|person| person.id).collect();
        self.contest.averages_request += 1;
        let id = self.contest.averages_request;
        if let Some(worker) = &mut self.statistics.worker {
            worker.read(
                id,
                Read::Averages {
                    players,
                    window: rules::HANDICAP_WINDOW,
                    least: rules::HANDICAP_RESULTS,
                },
            );
        }
    }

    /// Everybody in a contest with a handicap.
    fn contest_people(&self) -> Option<Vec<Person>> {
        if let Some(challenge) = &self.challenge {
            // The roster of the setup stays until the next one.
            return challenge
                .options
                .handicap
                .then(|| self.statistics.roster.clone());
        }
        let party = self.contest.party.as_ref()?;
        party.options.handicap.then(|| self.contest.people.clone())
    }

    pub(super) fn accept_averages(&mut self, id: u64, averages: Vec<Option<f64>>) {
        // A song that is sung keeps the handicap of its announcement.
        if id != self.contest.averages_request {
            return;
        }
        let kept = match (&mut self.challenge, &mut self.contest.party) {
            (Some(challenge), _) => &mut challenge.averages,
            (None, Some(party)) => &mut party.averages,
            _ => return,
        };
        if kept.len() == averages.len() {
            *kept = averages;
        }
    }

    /// The only drawn song of the round on the page of the party.
    pub(super) fn party_song(&self) -> Option<&rsing_library::SongIndexEntry> {
        let song = self.contest.drawn_song();
        let song = song.filter(|_| self.game.state == AppState::Party)?;
        self.game.library.get(song)
    }

    /// The page where the teams are put together.
    pub(super) fn party_setup_open(&self) -> bool {
        self.game.state == AppState::Party && self.contest.page == Page::Setup
    }

    /// The collage plays behind the pages without a song of their own.
    pub(super) fn party_shows_collage(&self) -> bool {
        self.contest.page != Page::Table && self.contest.drawn_song().is_none()
    }
}

impl Contest {
    /// The page of the help about the page that is open, and its heading.
    pub fn help(&self) -> (&'static str, Option<&'static str>) {
        match self.page {
            Page::Modes => ("modes", None),
            Page::Options if self.for_party => ("party", Some("ContestOptions")),
            Page::Options => ("challenge", Some("ContestOptions")),
            Page::Setup | Page::Round | Page::Table => ("party", None),
        }
    }

    /// What makes a page different from the last one.
    pub fn page_key(&self) -> u64 {
        let completed = self
            .party
            .as_ref()
            .map_or(0, |party| party.completed as u64);
        (self.page as u64) << 32 | completed
    }

    /// Everything that a key can move, for the sounds.
    pub fn seen(&self) -> impl std::hash::Hash + '_ {
        let players = &self.setup.players;
        let party = self.party.as_ref().map(|party| {
            let jokers: usize = party.teams.iter().map(|team| team.jokers).sum();
            let songs = party.current().map(|round| round.songs.drawn.clone());
            (party.focus, party.completed, jokers, songs)
        });
        (
            (self.page, self.option, self.mode, self.source.name()),
            (self.setup.focus(), self.setup.rounds, &self.setup.sizes),
            (players.adjusting, &players.names, &players.profile_ids),
            &players.numbers,
            party,
        )
    }
}

/// The pages of the party.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    contest: &Contest,
    options: &Options,
    difficulty: &str,
    library: &[rsing_library::SongIndexEntry],
    has_cover: bool,
    videos: bool,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let scale = rsing_ui::viewport_scale(w, h);
    let scene = party_screen::Scene {
        page: contest.page,
        setup: &contest.setup,
        options,
        for_party: contest.for_party,
        option: contest.option,
        mode: contest.mode,
        medley_songs: contest.medley_songs,
        difficulty,
        party: contest.party.as_ref(),
        library,
        has_cover,
        videos: videos.then_some([w, h]),
        notice: contest.notice,
    };
    let mut canvas = rsing_ui::stats::Canvas {
        gpu,
        text,
        list,
        hits,
        scale,
        left: (w - 1280.0 * scale) / 2.0,
    };
    party_screen::draw(&scene, &mut canvas);
}

#[cfg(test)]
#[path = "party_tests.rs"]
pub(super) mod tests;
