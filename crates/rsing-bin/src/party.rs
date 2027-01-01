//! The pages of Teams, and what all contests share: options, the choice of
//! modes, and the rules of a round while it is sung.
#[path = "contest_input.rs"]
mod contest_input;
use super::*;
use rsing_library::stats::{worker::Read, Person};
use rsing_library::ContestKind;
use rsing_ui::challenge::Challenge;
use rsing_ui::contest::{self, NotRecorded, Options, Source, Start};
use rsing_ui::party::{Control, Party, Setup};
use rsing_ui::party_screen::{self, OptionRow, Page, Target};
use rsing_ui::rules::{self, Mode, Progress, Referee, Verdict};
use rsing_ui::rules_screen::{mode_controls, ModeTarget};
use rsing_ui::silence::Silence;
use rsing_ui::song_model::SongModel;

/// How long the winners stay at least.
pub(super) const FINALE_MS: f64 = 800.0;
const NO_SONGS: &str = "No songs available in this category.";
const NO_OTHER_SONG: &str = "No other song available. You keep the joker.";
const BROKEN_SONG: &str = "This song can't be played. Draw a replacement for free.";
const BROKEN_MEDLEY: &str = "Medley unavailable. Choose another song or retry.";
const NO_RESULT: &str = "The result of this song was lost. Please sing it again.";
pub(super) const NO_AUDIO: &str = "Audio unavailable. Retry or use a joker.";

/// Everything about contests that is not in the running one itself.
pub(super) struct Contest {
    pub page: Page,
    pub board_focus: rsing_ui::board_screen::Focus,
    pub microphones: Option<usize>,
    pub mic_labels: Vec<(String, bool)>,
    pub mic_signals: Vec<rsing_ui::contest_screen::MicSignal>,
    pub phones: Vec<String>,
    pub controls: rsing_ui::contest_screen::Controls,
    /// Round control and filter confirmation to restore after checking the standings.
    round_opener: Option<(rsing_ui::contest_screen::Focus, bool)>,
    neighbor_key: Option<(String, u64)>,
    pub setup: Setup,
    /// The contest that is running. There is never more than one.
    pub game: Option<contest::Game>,
    /// Songs of the next contest; the other options are in the settings.
    source: Source,
    /// The options and the modes belong to Teams and not to a Challenge.
    pub for_party: bool,
    option: OptionRow,
    mode: ModeTarget,
    /// Songs of the source that suit a medley, counted when the list of modes opens.
    medley_songs: usize,
    /// The list of modes was opened from the settings.
    from_settings: bool,
    pub notice: Option<&'static str>,
    /// The number of the round that is sung.
    round: usize,
    /// Judges the song that is sung.
    referee: Option<Referee>,
    /// Where the song has no sound, in the modes Music Off.
    pub silence: Silence,
    /// The next line of every singer that is not finished yet.
    judged: Vec<usize>,
    /// A bar was full in Pitch Perfect, and nobody has heard it yet.
    rings: bool,
    /// The round that has just ended.
    pub last: Option<Verdict>,
    /// Its number, until the statistics have got it.
    pub recorded: Option<usize>,
    averages_request: u64,
}

impl Contest {
    pub fn new(settings: &rsing_library::Settings) -> Self {
        Self {
            page: Page::Setup,
            board_focus: Default::default(),
            microphones: None,
            mic_labels: Vec::new(),
            mic_signals: Vec::new(),
            phones: Vec::new(),
            controls: Default::default(),
            round_opener: None,
            neighbor_key: None,
            setup: Setup::from_settings(ContestKind::Teams, settings),
            game: None,
            source: Source::All,
            for_party: true,
            option: OptionRow::default(),
            mode: ModeTarget::Mode(0),
            medley_songs: usize::MAX,
            from_settings: false,
            notice: None,
            round: 0,
            referee: None,
            silence: Silence::default(),
            judged: Vec::new(),
            rings: false,
            last: None,
            recorded: None,
            averages_request: 0,
        }
    }

    pub fn begin(&mut self, game: contest::Game) {
        self.board_focus = rsing_ui::board_screen::Focus::for_game(&game);
        self.controls = Default::default();
        self.round_opener = None;
        self.neighbor_key = None;
        self.game = Some(game);
        self.notice = None;
    }

    /// No contest is running any more.
    pub fn end(&mut self) {
        self.round_opener = None;
        self.game = None;
        self.last = None;
        self.recorded = None;
        self.referee = None;
        self.notice = None;
        self.page = Page::Setup;
    }

    pub fn challenge(&self) -> Option<&Challenge> {
        match &self.game {
            Some(contest::Game::Challenge(challenge)) => Some(challenge),
            _ => None,
        }
    }

    pub fn challenge_mut(&mut self) -> Option<&mut Challenge> {
        match &mut self.game {
            Some(contest::Game::Challenge(challenge)) => Some(challenge),
            _ => None,
        }
    }

    pub fn party(&self) -> Option<&Party> {
        match &self.game {
            Some(contest::Game::Teams(party)) => Some(party),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn party_mut(&mut self) -> Option<&mut Party> {
        match &mut self.game {
            Some(contest::Game::Teams(party)) => Some(party),
            _ => None,
        }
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
            if let Some(game) = &self.game {
                for (seat, name) in session.names.iter_mut().enumerate() {
                    let turn = referee.turn(seat).map(|(turn, _)| turn);
                    let singer = turn.and_then(|turn| game.core().member_at(seat, turn));
                    if let Some(place) = singer {
                        game.core().name(place).clone_into(name);
                    }
                }
            }
        }
        // The excerpts of a medley are judged together at its end.
        let judged = self
            .game
            .as_ref()
            .filter(|_| referee.mode().medley().is_none());
        session.show.winner = judged.map(|game| game.core().crown(&referee.verdict()));
        session.show.set_inked(referee.inked());
        *scores = referee.points();
        referee.ended()
    }

    /// Team Singing: who gets the microphone next.
    pub fn next_singers(&self) -> Vec<Option<(String, usize)>> {
        let (Some(referee), Some(game)) = (&self.referee, &self.game) else {
            return Vec::new();
        };
        let next = |seat| {
            let (turn, lines) = referee.turn(seat)?.1?;
            let place = game.core().member_at(seat, turn)?;
            Some((game.core().name(place).to_string(), lines))
        };
        (0..referee.contestants().len()).map(next).collect()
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
    pub(super) fn in_contest(&self) -> bool {
        self.contest.game.is_some()
    }

    /// The playlists of the library: name and songs, as places in the library.
    pub(super) fn playlists(&self) -> Vec<(String, Vec<usize>)> {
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
            ..self.setup_options(party)
        }
    }

    /// The options for the pages, in every frame. They show only the name of the
    /// source, so nobody has to look for its songs.
    pub(super) fn shown_contest_options(&self) -> Options {
        Options {
            source: match &self.contest.source {
                Source::Playlist { name, .. } => Source::Playlist {
                    name: name.clone(),
                    songs: Vec::new(),
                },
                source => source.clone(),
            },
            ..self.setup_options(self.contest.for_party)
        }
    }

    /// Playlists or songs may have changed since the source was chosen.
    pub(super) fn renew_contest_source(&mut self) {
        self.contest.source = self.contest_options(self.contest.for_party).source;
        self.count_medley_songs();
    }

    pub(super) fn open_contest_setup(&mut self, kind: ContestKind) {
        // The global QR card has no roster. Here the next F10 must open the invitation.
        if self.phone_desk.card().is_some() {
            self.toggle_phones();
        }
        let previous = self.contest.setup_kind();
        self.leave_modes();
        self.song_select = rsing_ui::SongSelectState::for_challenge(&self.game.library);
        self.contest.for_party = kind != ContestKind::Single;
        self.contest.page = Page::Setup;
        if kind == ContestKind::Single {
            self.challenge_setup = Self::saved_challenge_setup(&self.settings);
            self.challenge_setup.players.focus = self.challenge_setup.players.num_players;
            self.game.state = AppState::ChallengeSetup;
        } else {
            self.contest.setup = Setup::from_settings(kind, &self.settings);
            self.game.state = AppState::Party;
        }
        self.limit_setup_singers();
        let prefs = self.settings.contest_setups.kinds.get(kind.code());
        if previous != kind {
            self.contest.source = Source::All;
        }
        if let Some(prefs) = prefs {
            self.contest.source = if let Some(name) = &prefs.playlist {
                Source::Playlist {
                    name: name.clone(),
                    songs: vec![],
                }
            } else if let Some(folder) = &prefs.folder {
                Source::Folder(folder.clone())
            } else {
                Source::All
            };
        }
        self.renew_contest_source();
    }

    #[cfg(test)]
    pub(super) fn open_party(&mut self) {
        self.open_contest_setup(ContestKind::Teams);
    }

    /// Settings may be from another evening, and microphones can leave during setup.
    pub(super) fn limit_setup_singers(&mut self) {
        let inputs = self.contest.microphones;
        if self.game.state == AppState::ChallengeSetup {
            self.challenge_setup.limit_singers(inputs);
        } else if self.party_setup_open() {
            self.contest.setup.limit_singers(inputs);
        }
    }

    fn setup_options(&self, party: bool) -> Options {
        let kind = if party {
            self.contest.setup.kind
        } else {
            ContestKind::Single
        };
        let mut options = Options::for_kind(&self.settings, kind);
        if kind == ContestKind::Tournament {
            options.groups = self.contest.setup.groups;
        }
        options
    }

    pub(super) fn change_single(&mut self, offset: usize, delta: i32) {
        let setup = &mut self.challenge_setup;
        let n = setup.players.num_players;
        let limit = contest::SingerLimit::of(ContestKind::Single, n, self.contest.microphones);
        match offset {
            0 => self.change_setup_count(delta),
            1 => {
                let count = (setup.singers as i32 + delta).clamp(2, limit.most as i32) as usize;
                if count != setup.singers {
                    setup.singers = count;
                    setup.reset_rounds();
                }
            }
            2 => setup.rounds = setup.lineup().change_songs(setup.rounds, delta),
            3 => setup.change_rounds(delta),
            7 => {
                self.save_setup_profiles();
                return self.open_contest_setup(ContestKind::League);
            }
            8 => {
                setup.players.focus = n + offset;
                return self.toggle_phones();
            }
            9 => {
                setup.players.focus = n + offset;
                return self.open_contest_mics();
            }
            _ => return,
        }
        let players = &mut self.challenge_setup.players;
        players.focus = players.num_players + offset;
        self.save_setup_profiles();
    }

    pub(super) fn take_phones(&mut self) {
        let Some(invite) = self.phone_desk.invitation() else {
            return;
        };
        let guests: Vec<_> = invite.arrivals().map(str::to_owned).collect();
        if guests.is_empty() {
            return;
        }
        self.toggle_phones();
        let players = self.setup_players();
        let count = players.num_players;
        for guest in guests {
            let free = (0..count).filter(|&i| players.names[i].trim().is_empty());
            // A guest may have signed in as the numbered default of a place.
            let slot = free.min_by_key(|&i| players.guest(i) != guest);
            let Some(slot) = slot else {
                break;
            };
            players.names[slot] = guest;
            players.profile_ids[slot] = None;
        }
        players.reset_entry();
        let focus = players.focus;
        if self.party_setup_open() {
            self.contest.setup.set_focus(if focus < count {
                Control::Player(focus)
            } else {
                Control::Start
            });
        }
        self.contest.phones = self.phone_desk.connected_names();
        self.contest.notice = None;
        self.save_setup_profiles();
    }

    pub(super) fn remember_people(&mut self) {
        let Some(game) = &self.contest.game else {
            return;
        };
        let core = game.core();
        let saved = &mut self.settings.contest_setups;
        saved.ids.clear();
        saved.names.clear();
        saved.teams.clear();
        for side in &core.sides {
            let from = saved.names.len();
            for member in side
                .members
                .iter()
                .map(|&i| &core.people[i])
                .filter(|p| p.takes_part())
            {
                saved.names.push(member.name().to_owned());
                saved.ids.push(member.person().id.clone());
            }
            let n = saved.names.len() - from;
            if n > 0 && game.kind().limits().teams.is_some() {
                saved.teams.push(n);
            }
        }
        self.save_settings();
    }

    /// The options of this kind stay in its own part of the settings.
    fn keep_setup_options(&mut self, options: &Options) {
        let kind = self.contest.setup_kind();
        let prefs = self
            .settings
            .contest_setups
            .kinds
            .entry(kind.code().into())
            .or_default();
        prefs.choose_singers = options.choose_singers;
        prefs.jokers = Some(options.jokers);
        prefs.handicap = Some(options.handicap);
        prefs.difficulty = Some(options.difficulty.clone());
        prefs.board_size = Some(options.board.size);
        prefs.hidden_modes = options.board.hidden_modes;
        prefs.groups = options.groups;
        prefs.third_place = Some(options.bracket.third_place);
        prefs.best_of_three = options.bracket.best_of_three;
        prefs.consolation = options.bracket.consolation;
        prefs.folder = match &options.source {
            Source::Folder(folder) => Some(folder.clone()),
            _ => None,
        };
        prefs.playlist = match &options.source {
            Source::Playlist { name, .. } => Some(name.clone()),
            _ => None,
        };
    }

    /// The options of a Challenge or of Teams, from its setup page.
    pub(super) fn open_contest_options(&mut self, party: bool) {
        self.contest.for_party = party;
        self.renew_contest_source();
        self.contest.option =
            party_screen::option_rows(self.contest.setup_kind(), self.contest.setup.groups)[0].0;
        self.contest.page = Page::Options;
        self.game.state = AppState::Party;
    }

    pub(super) fn open_mode_list(&mut self, from_settings: bool) {
        self.contest.from_settings = from_settings;
        if from_settings && self.contest.for_party && self.contest.setup.kind != ContestKind::Teams
        {
            self.contest.setup = Setup::from_settings(ContestKind::Teams, &self.settings);
        }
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
                let rows = party_screen::option_rows(page.setup_kind(), page.setup.groups);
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
            Page::Round | Page::Table => self.round_key(key),
        }
    }

    /// A click on one of the pages.
    pub(super) fn party_click(&mut self, target: Target) {
        let contest = &mut self.contest;
        match target {
            Target::PhonePage(delta) => self.turn_phones(delta),
            Target::TakePhones => self.take_phones(),
            Target::Board(target) => self.board_click(target),
            Target::Single(offset, delta) => self.change_single(offset, delta),
            Target::Action(focus) => self.contest_press(focus),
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
            Target::Continue => self.contest_press(rsing_ui::contest_screen::Focus::Start),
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
                let rows = party_screen::option_rows(contest.setup_kind(), contest.setup.groups);
                contest.option = party_screen::turn(&rows, contest.option, steps);
            }
            Page::Modes => {
                contest.mode = party_screen::turn(&mode_controls(), contest.mode, steps);
            }
            Page::Round => {
                if let Some(game) = &contest.game {
                    let targets = contest.navigation_targets(game, false);
                    let selected = contest.controls.selected(game, &targets);
                    let next = party_screen::turn(&targets, selected, steps);
                    self.set_round_focus(next);
                }
            }
            Page::Table => {}
        }
    }

    fn party_setup_key(&mut self, key: KeyCode) {
        use rsing_ui::navigation::Direction;
        if key == KeyCode::KeyM {
            return self.open_contest_mics();
        }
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
            KeyCode::Escape => self.game.state = AppState::PartyMenu,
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
            Control::Teams
            | Control::Rounds
            | Control::Size(_)
            | Control::Singers
            | Control::Songs => setup.players.adjusting = true,
            Control::AddTeam => {
                if setup.kind == ContestKind::Teams
                    && setup.sizes.len() < rsing_library::settings::PARTY_TEAMS_MAX
                {
                    setup.change_teams(1);
                }
                setup.set_focus(Control::Size(setup.sizes.len() - 1));
                self.save_setup_profiles();
            }
            Control::TeamName(team) => self.rename_team(team),
            Control::Phones => self.toggle_phones(),
            Control::TournamentKind
                if setup.kind == ContestKind::Tournament && !setup.large_tournament() =>
            {
                setup.groups = !setup.groups;
                setup.limit_singers(self.contest.microphones);
                self.save_setup_profiles();
            }
            Control::TournamentKind => {}
            Control::ChallengeKind => {
                self.save_setup_profiles();
                self.open_contest_setup(ContestKind::Single);
            }
            Control::Shuffle => {
                let seed = self.contest_seed();
                self.contest.setup.shuffle(seed);
                self.save_setup_profiles();
            }
            Control::Player(i) => {
                setup.set_focus(Control::Player(i));
                self.open_profiles();
            }
            Control::Microphones => self.open_contest_mics(),
            Control::Options => self.open_contest_options(true),
            Control::Back => self.game.state = AppState::PartyMenu,
            Control::Start => self.start_party(),
        }
    }

    fn change_party_setup(&mut self, delta: i32) {
        let setup = &mut self.contest.setup;
        match setup.focus() {
            Control::Teams => setup.change_teams(delta),
            Control::Rounds => setup.change_rounds(delta),
            Control::Size(team) => setup.change_size(team, delta),
            Control::Singers => {
                let limit = contest::SingerLimit::of(
                    setup.kind,
                    setup.sizes.len(),
                    self.contest.microphones,
                );
                let count = (setup.singers as i32 + delta).clamp(2, limit.most as i32) as usize;
                if count != setup.singers {
                    setup.singers = count;
                    setup.reset_rounds();
                }
            }
            Control::Songs => setup.rounds = setup.lineup().change_songs(setup.rounds, delta),
            _ => return,
        }
        self.save_setup_profiles();
    }

    /// Keep the teams of the setup page for the next evening.
    pub(super) fn save_party_setup(&mut self) {
        let setup = &self.contest.setup;
        let count = setup.players.num_players;
        let saved = &mut self.settings.contest_setups;
        saved.names = setup.players.names[..count].to_vec();
        saved.ids = setup.players.profile_ids[..count].to_vec();
        if setup.kind.limits().teams.is_some() {
            saved.teams.clone_from(&setup.sizes);
        }
        let prefs = saved.kinds.entry(setup.kind.code().into()).or_default();
        prefs.teams.clone_from(&setup.sizes);
        prefs.team_names.clone_from(&setup.team_names);
        prefs.rounds = Some(setup.rounds);
        prefs.singers = Some(setup.singers);
        prefs.groups = setup.groups;
    }

    fn contest_seed(&mut self) -> u64 {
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
        let kind = self.contest.setup_kind();
        let mut options = self.shown_contest_options();
        let people = self.contest.setup.players.num_players;
        if !self.contest.option.available(people) {
            return;
        }
        match self.contest.option {
            OptionRow::Handicap => options.handicap ^= true,
            OptionRow::Difficulty => {
                let levels = rsing_library::DIFFICULTIES;
                if let Some(level) = cycled(&levels, &options.difficulty.as_str(), delta) {
                    options.difficulty = level.to_string();
                }
            }
            OptionRow::Songs => {
                let current = self.contest_options(self.contest.for_party).source;
                if let Some(source) = cycled(&self.contest_sources(), &current, delta) {
                    self.contest.source = source.clone();
                    options.source = source;
                    self.count_medley_songs();
                }
            }
            OptionRow::Singers => options.choose_singers ^= true,
            OptionRow::Jokers => {
                if let Some((range, _)) = kind.jokers() {
                    options.jokers =
                        (options.jokers as i32 + delta).rem_euclid(range.count() as i32) as usize;
                }
            }
            OptionRow::BoardSize => {
                options.board.size = (options.board.size as i32 + delta).rem_euclid(3) as usize + 3
            }
            OptionRow::HiddenModes => options.board.hidden_modes ^= true,
            OptionRow::ThirdPlace => options.bracket.third_place ^= true,
            OptionRow::BestOfThree => options.bracket.best_of_three ^= true,
            OptionRow::Consolation => options.bracket.consolation ^= true,
            OptionRow::Modes | OptionRow::Back => return,
        }
        self.keep_setup_options(&options);
        self.save_settings();
    }

    fn press_mode(&mut self) {
        let party = self.contest.for_party;
        let options = self.setup_options(party);
        let conditions = self.contest.conditions(&options);
        let mut modes = options.modes;
        match self.contest.mode {
            // The page tells the reason.
            ModeTarget::Mode(i) if Mode::ALL[i].obstacle(conditions).is_some() => {
                return;
            }
            ModeTarget::Mode(i) => contest::toggle_mode(&mut modes, Mode::ALL[i]),
            ModeTarget::Standard => modes = Mode::standard_selection(),
            ModeTarget::All => modes = Mode::ALL.to_vec(),
            ModeTarget::None => modes.clear(),
            ModeTarget::Back => return self.close_mode_list(),
        }
        let kind = self.contest.setup_kind();
        contest::save_modes_for(&mut self.settings, kind, &modes);
        self.save_settings();
    }

    fn start_party(&mut self) {
        self.limit_setup_singers();
        let options = self.contest_options(true);
        self.contest.notice = None;
        if options.source.pool(&self.game.library, None).is_empty() {
            self.contest.notice = Some(NO_SONGS);
            return;
        }
        if !self.resolve_roster() {
            if self.statistics.notice == Some(stats::TWICE) {
                let place = self.contest.setup.players.focus;
                self.contest.setup.set_focus(Control::Player(place));
            }
            return;
        }
        self.save_setup_profiles();
        let setup = &self.contest.setup;
        let kind = setup.kind;
        let at_once = match kind {
            ContestKind::Teams => setup.sizes.len(),
            ContestKind::Tournament if setup.groups => setup.singers,
            ContestKind::League => setup.singers,
            _ => 2,
        };
        if self.start_contest(kind, setup.teams(), at_once, setup.rounds, options) {
            self.show_contest(
                if matches!(kind, ContestKind::TicTacToe | ContestKind::Tournament) {
                    Page::Table
                } else {
                    Page::Round
                },
            );
        }
    }

    /// Begin a contest with everybody of the setup page. False if it cannot be played with so
    /// many people or rounds.
    pub(super) fn start_contest(
        &mut self,
        kind: ContestKind,
        teams: Vec<Vec<usize>>,
        at_once: usize,
        rounds: usize,
        options: Options,
    ) -> bool {
        if (matches!(kind, ContestKind::Single | ContestKind::League) || options.groups)
            && self.contest.microphones.is_some_and(|n| at_once > n.max(2))
        {
            self.contest.notice = Some("F10: connect phones");
            return false;
        }
        let library = &self.game.library;
        let tagged = options.medley_tagged;
        let medley_songs = options.source.medley_pool(library, None, tagged).len();
        let start = Start {
            kind,
            people: self.statistics.roster.clone(),
            teams,
            at_once,
            rounds,
            options,
            medley_songs,
            seed: self.contest_seed(),
        };
        let game = contest::Game::start(start);
        let Some(mut game) = game else {
            return false;
        };
        if kind.limits().teams.is_some() {
            game.core_mut()
                .set_team_names(&self.contest.setup.team_names);
        }
        let playlists = self.playlists();
        game.core_mut().offer_choices(&self.game.library, playlists);
        self.contest.begin(game);
        self.record_contest_start();
        self.request_averages();
        true
    }

    /// Draw the song of the round. Another one costs a joker, in Teams one of `team`.
    pub(super) fn draw_contest_song(&mut self, team: Option<usize>) {
        let random = self.next_random();
        let Some(game) = &mut self.contest.game else {
            return;
        };
        let pool = game.pool(&self.game.library);
        let replacing = game.core().ready();
        let refused = game.draw(&pool, random, team);
        self.contest.notice = if replacing {
            refused.then_some(NO_OTHER_SONG)
        } else {
            draw_notice(&pool, refused)
        };
        self.contest.controls.reset();
        self.keep_contest();
        self.update_neighbors();
    }

    /// Count the songs of the round in: one, or the excerpts of a medley.
    pub(super) fn start_contest_round(&mut self) {
        let game = self.contest.game.as_mut();
        let Some(call) = game.and_then(|game| game.call(&self.game.library)) else {
            return;
        };
        self.tell_contest();
        self.intermission.heard = vec![false; call.names.len()];
        self.intermission.waived = vec![false; call.names.len()];
        self.contest.round = call.round;
        self.contest.referee = None;
        self.contest.last = None;
        self.contest.recorded = None;
        self.contest.notice = None;
        self.medley.enabled = call.mode.medley().is_some();
        self.game.confirm_players(call.names);
        if self.medley.enabled {
            self.start_medley_round(call.songs);
        } else if let Some(song) = call.songs.last() {
            self.game.select_song(*song);
        }
    }

    /// Mode, singers and chance of the round that is sung.
    pub(super) fn round_rules(&self) -> Option<(Mode, Vec<rules::Entrant>, u64)> {
        let game = self.contest.game.as_ref()?;
        Some((game.mode()?, game.entrants(), game.round_seed()))
    }

    /// The mode of the round that is sung or comes next.
    pub(super) fn round_mode(&self) -> Option<Mode> {
        self.contest.game.as_ref()?.mode()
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
    /// options say so and somebody has sung. Otherwise it is sung again.
    pub(super) fn abandoned_round_counts(&mut self, session: &GameplaySession) -> bool {
        let begun = self.contest.begun();
        let Some(game) = &mut self.contest.game else {
            return false;
        };
        let counts = game.core().counts_when_left() && begun;
        let Some(referee) = self.contest.referee.take().filter(|_| counts) else {
            game.core_mut().begin_again();
            return false;
        };
        let verdict = Verdict {
            // Half a song is no result of a song.
            unchanged: false,
            ..referee.verdict()
        };
        self.results = session.result_rows();
        self.record_verdict(verdict);
        true
    }

    fn record_verdict(&mut self, verdict: Verdict) {
        let Some(game) = &mut self.contest.game else {
            return;
        };
        match game.record(self.contest.round, verdict.clone()) {
            Ok(number) => {
                self.contest.last = Some(verdict);
                self.contest.recorded = Some(number);
                self.keep_contest();
                self.game.state = AppState::Results;
                self.open_results();
            }
            // It has its result already, and the table shows it.
            Err(NotRecorded::Round | NotRecorded::Over) => {
                if self.game.state != AppState::Results {
                    self.show_contest(Page::Table);
                }
            }
            Err(why @ (NotRecorded::Songs | NotRecorded::Singers)) => {
                debug_assert!(false, "round {}: {why:?}", self.contest.round);
                self.contest_problem(NO_RESULT, true);
            }
        }
    }

    /// The page of the round or the table, wherever the running contest has it.
    pub(super) fn show_contest(&mut self, page: Page) {
        let opener = self
            .contest
            .round_opener
            .take()
            .filter(|_| page == Page::Round);
        self.contest.controls.reset();
        self.contest.controls.from_round = false;
        if let Some((focus, confirmed)) = opener {
            self.set_round_focus(focus);
            self.contest.controls.filter_confirmed = confirmed;
        } else if page == Page::Round && self.contest.challenge().is_some_and(|c| c.chooses()) {
            self.set_round_focus(rsing_ui::contest_screen::Focus::Kind);
        } else if let Some(c) = self.contest.challenge_mut() {
            c.focus = rsing_ui::challenge::RoundFocus::Primary;
        }
        if let Some(game) = &mut self.contest.game {
            *game.presentation_ms() = 0.0;
            if page == Page::Table {
                self.contest.board_focus = rsing_ui::board_screen::Focus::for_game(game);
            }
        }
        self.resume_contest(page);
    }

    /// Return from a dialog without resetting the round, the selected
    /// control or the bracket that was visible under it.
    pub(super) fn resume_contest(&mut self, page: Page) {
        self.game.state = match (&self.contest.game, page) {
            (Some(contest::Game::Challenge(_)), Page::Table) => AppState::ChallengeTable,
            (Some(contest::Game::Challenge(_)), _) => AppState::ChallengeRound,
            _ => {
                self.contest.page = page;
                AppState::Party
            }
        };
    }

    /// Whether the table says who has won the contest.
    pub(super) fn shows_contest_winner(&self) -> bool {
        let table = match self.game.state {
            AppState::ChallengeTable => true,
            AppState::Party => self.contest.page == Page::Table,
            _ => false,
        };
        let game = self.contest.game.as_ref().filter(|_| table);
        game.is_some_and(|game| game.finished() && !game.leaders().is_empty())
    }

    /// The last excerpt of a medley in a contest was sung.
    pub(super) fn finish_contest_medley(&mut self) {
        self.finish_contest_round();
        if self.game.state != AppState::Results {
            self.medley.enabled = false;
        }
        self.record_medley_round();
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
        if let Some(game) = &mut self.contest.game {
            match broken {
                Some(_) => game.discard(broken),
                None => game.core_mut().begin_again(),
            }
        }
        self.contest_problem(BROKEN_MEDLEY, failed);
    }

    /// Back on the page of the round, with a reason.
    pub(super) fn contest_problem(&mut self, reason: &'static str, shown: bool) {
        self.contest.notice = shown.then_some(reason);
        self.show_contest(Page::Round);
    }

    /// The drawn song cannot be played: let the players draw another one.
    pub(super) fn discard_contest_song(&mut self) {
        if let Some(game) = &mut self.contest.game {
            game.discard(self.game.session.song_index);
        }
        self.contest_problem(BROKEN_SONG, true);
    }

    pub(super) fn leave_contest(&mut self) {
        self.keep_contest();
        self.record_contest_end();
        self.dismiss_contest();
        self.contest.end();
        self.game.session = Default::default();
        self.game.players = Default::default();
        self.open_cards(AppState::PartyMenu);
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
        let game = self.contest.game.as_ref()?;
        let handicap = game.options().handicap;
        handicap.then(|| game.core().persons())
    }

    pub(super) fn accept_averages(&mut self, id: u64, averages: Vec<Option<f64>>) {
        // A song that is sung keeps the handicap of its announcement.
        if id != self.contest.averages_request {
            return;
        }
        if let Some(game) = &mut self.contest.game {
            game.set_averages(averages);
        }
    }

    /// Opening the standings leaves the round's preview and its clock alone.
    /// Once the result is in, the next round has no song yet.
    pub(super) fn contest_preview(&self) -> Option<&rsing_library::SongIndexEntry> {
        let round = self.contest.game.as_ref()?.core().current()?;
        let plays = match self.game.state {
            AppState::ChallengeRound | AppState::ChallengeTable => true,
            AppState::Party => {
                matches!(self.contest.page, Page::Round | Page::Table)
                    && round.mode.medley().is_none()
            }
            _ => false,
        };
        self.game.library.get(round.song().filter(|_| plays)?)
    }

    /// The page where the teams are put together.
    pub(super) fn party_setup_open(&self) -> bool {
        self.game.state == AppState::Party && self.contest.page == Page::Setup
    }
}

impl Contest {
    pub(super) fn round_view<'a>(
        &'a self,
        game: &'a contest::Game,
        library: &'a [rsing_library::SongIndexEntry],
        preview: Option<&'a preview::SongPreview>,
    ) -> rsing_ui::contest_screen::Scene<'a> {
        let song = game
            .core()
            .current()
            .and_then(|r| r.song())
            .and_then(|i| library.get(i));
        let current = preview.zip(song);
        let duration = current.and_then(|(p, song)| p.audio_duration_ms(&song.txt_path));
        let words = current.and_then(|(p, song)| {
            let at = match game {
                contest::Game::Challenge(c) => c.preview_position_ms,
                _ => p.audio_position_ms(&song.txt_path),
            }?;
            Some((p.words(&song.txt_path)?, at))
        });
        rsing_ui::contest_screen::Scene {
            game,
            controls: &self.controls,
            library,
            microphones: self.microphones,
            mic_labels: &self.mic_labels,
            mic_signals: &self.mic_signals,
            notice: self.notice,
            duration,
            words,
        }
    }

    pub(super) fn setup_kind(&self) -> ContestKind {
        if self.for_party {
            self.setup.kind
        } else {
            ContestKind::Single
        }
    }
    pub(super) fn conditions(&self, options: &Options) -> rules::Conditions {
        let kind = self.setup_kind();
        let teams = if self.for_party {
            self.setup.teams()
        } else {
            Vec::new()
        };
        let singers = match kind {
            ContestKind::Teams => teams.len(),
            ContestKind::Tournament if self.setup.groups => self.setup.singers,
            ContestKind::League => self.setup.singers,
            _ => 2,
        };
        Start {
            kind,
            people: Vec::new(),
            teams,
            at_once: singers,
            rounds: self.setup.rounds,
            options: options.clone(),
            medley_songs: self.medley_songs,
            seed: 0,
        }
        .conditions()
    }
    /// The page of the help about the page that is open, and its heading.
    pub fn help(&self) -> (&'static str, Option<&'static str>) {
        let kind = self
            .game
            .as_ref()
            .map_or_else(|| self.setup_kind(), contest::Game::kind);
        if self.page != Page::Modes {
            match kind {
                ContestKind::Tournament => {
                    let groups = self.game.as_ref().map_or(self.setup.groups, |game| {
                        matches!(game, contest::Game::Groups(_))
                    });
                    return (
                        "party",
                        Some(if groups {
                            "GroupTournament"
                        } else {
                            "Tournament"
                        }),
                    );
                }
                ContestKind::TicTacToe => return ("party", Some("TicTacToe")),
                ContestKind::League => return ("challenge", None),
                _ => {}
            }
        }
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
            .game
            .as_ref()
            .map_or(0, |game| game.core().completed as u64);
        (self.page as u64) << 32 | completed
    }

    /// Everything that a key can move, for the sounds.
    pub fn seen(&self) -> impl std::hash::Hash + '_ {
        let players = &self.setup.players;
        let party = self.party().map(|party| {
            let jokers: usize = party.sides.iter().map(|team| team.jokers).sum();
            let songs = party.current().map(|round| round.songs.drawn.clone());
            (party.focus, party.completed, jokers, songs)
        });
        (
            (self.page, self.option, self.mode, self.source.name()),
            (self.setup.focus(), self.setup.rounds, &self.setup.sizes),
            (players.adjusting, &players.names, &players.profile_ids),
            &players.numbers,
            (self.board_focus, self.controls.focus),
            party,
        )
    }
}

/// The pages of the party.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    contest: &Contest,
    options: &Options,
    preview: Option<&preview::SongPreview>,
    library: &[rsing_library::SongIndexEntry],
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
        kind: contest.setup_kind(),
        microphones: contest.microphones,
        phones: &contest.phones,
        option: contest.option,
        mode: contest.mode,
        conditions: contest.conditions(options),
        difficulty: &options.difficulty,
        party: contest.party(),
        round: contest
            .game
            .as_ref()
            .map(|game| contest.round_view(game, library, preview)),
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
    if let Some(game) = &contest.game {
        if contest.page == Page::Table
            && matches!(
                game,
                contest::Game::Tournament(_)
                    | contest::Game::Groups(_)
                    | contest::Game::TicTacToe(_)
            )
        {
            return rsing_ui::board_screen::draw(game, &contest.board_focus, &mut canvas);
        }
        if contest.page == Page::Table && matches!(game, contest::Game::Challenge(_)) {
            return contest
                .round_view(game, library, preview)
                .draw(true, &mut canvas);
        }
    }
    party_screen::draw(&scene, &mut canvas);
}

#[cfg(test)]
#[path = "party_tests.rs"]
pub(super) mod tests;
