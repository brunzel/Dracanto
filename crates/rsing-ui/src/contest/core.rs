//! What all kinds of a contest have in common: who takes part, the rounds with their songs,
//! jokers and results, and chance.
//!
//! A *place* is a number in [`Core::people`]. One person at a time holds it. A *side* is what
//! competes: a team, or somebody who sings alone. In a contest of single people both numbers
//! are the same. A *seat* is a microphone of a round.
//!
//! The kinds ([`crate::challenge::Challenge`], [`crate::party::Party`], [`super::Board`] and
//! [`super::Bracket`]) hold a core and know the rest: who sings in which round, what is planned
//! anew when people come and go, and when it is over.

use rsing_library::saved_contests::{Presence, SavedEnd};
use rsing_library::stats::{self, Holder, Person};
use rsing_library::{ContestKind, SongIndexEntry};

use super::points::{only_winner, round_winners, Outcome, Scoring};
use super::{Choice, Deck, Options, Songs, Source, Start};
use crate::rng::Lcg;
use crate::rules::{another_mode, Conditions, Entrant, Mode, Verdict};

/// Somebody who takes part, or did so.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    /// All who had the place, one after the other. The last one has it now.
    pub holders: Vec<Holder>,
    pub presence: Presence,
    /// How many songs were sung from this place. Team Singing does not count.
    pub sung: usize,
    /// So many songs count as sung for somebody who came later, so that the others are not
    /// passed over until the new one has caught up.
    pub(super) head_start: usize,
    /// Average of the latest results, if there are enough.
    pub average: Option<f64>,
}

impl Member {
    pub(super) fn new(person: Person, since: usize) -> Self {
        Self {
            holders: vec![Holder { since, person }],
            presence: Presence::Here,
            sung: 0,
            head_start: 0,
            average: None,
        }
    }

    pub fn person(&self) -> &Person {
        // Nobody can take the last holder away.
        &self.holders[self.holders.len() - 1].person
    }

    pub fn name(&self) -> &str {
        &self.person().name
    }

    pub fn here(&self) -> bool {
        self.presence == Presence::Here
    }

    /// In the room or not: somebody who pauses will come back.
    pub fn takes_part(&self) -> bool {
        self.presence != Presence::Out
    }

    /// Who had the place when round `number` was sung, or has it if that is still to come.
    fn holder_at(&self, number: usize) -> &Person {
        let mut holders = self.holders.iter().rev();
        let holder = holders.find(|holder| holder.since <= number);
        holder.map_or(self.person(), |holder| &holder.person)
    }
}

/// A team, or somebody who sings alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    /// Only a name chosen by the players, never the translated team number.
    pub name: String,
    /// Places in [`Core::people`].
    pub members: Vec<usize>,
    /// Jokers that are left, if they do not belong to the round.
    pub jokers: usize,
}

/// One microphone of a round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    /// Place in [`Core::sides`].
    pub side: usize,
    /// Place in [`Core::people`]. Unknown for a later round, or until the team has chosen.
    pub singer: Option<usize>,
}

/// What a round decides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stake {
    /// It gives points for the standings.
    #[default]
    Points,
    /// A field of the board that the team whose turn it is has still to choose. Before that
    /// the round has neither a mode nor a song.
    AnyField,
    Field(usize),
    /// The whole board: it is full, and both teams have the same number of fields.
    Board,
    /// A duel of the bracket.
    Duel(usize),
    /// A group or a tiebreak of that group.
    Group(usize),
}

#[derive(Clone, Debug)]
pub struct Round {
    pub stake: Stake,
    pub mode: Mode,
    /// One for each microphone. The first side of a Challenge chooses where the song comes
    /// from.
    pub seats: Vec<Seat>,
    pub songs: Songs,
    /// Jokers that are left, if they belong to the round.
    pub jokers: usize,
    /// Places in [`Core::choices`] and in its shelves. At first all songs.
    pub choice: [usize; 2],
    /// The ones that the last song was drawn from.
    pub drawn_from: [usize; 2],
    /// How the round ended, with the hits of a mode that counts them.
    pub verdict: Option<Verdict>,
    /// What it gave, one for each seat. Empty before the end.
    pub outcomes: Vec<Outcome>,
    /// Raised when the round begins again, so that chance is another one.
    pub attempt: u64,
}

impl Round {
    pub(crate) fn new(mode: Mode, seats: Vec<Seat>, jokers: usize) -> Self {
        Self {
            stake: Stake::Points,
            mode,
            seats,
            songs: Songs::default(),
            // Only a Challenge has round jokers. Its medleys never have any,
            // including when a round comes from an older saved game.
            jokers: if mode.medley().is_some() { 0 } else { jokers },
            choice: [0; 2],
            drawn_from: [0; 2],
            verdict: None,
            outcomes: Vec::new(),
            attempt: 0,
        }
    }

    /// The last drawn song; only a medley has more.
    pub fn song(&self) -> Option<usize> {
        self.songs.drawn.last().copied()
    }

    /// Every song is drawn that the round needs to start.
    pub fn ready(&self) -> bool {
        self.songs.complete(self.mode)
    }

    /// The places of the singers who are known, one after the other.
    pub fn singers(&self) -> Vec<usize> {
        self.seats.iter().filter_map(|seat| seat.singer).collect()
    }

    pub fn sides(&self) -> Vec<usize> {
        self.seats.iter().map(|seat| seat.side).collect()
    }

    /// The microphone of a side.
    pub fn seat_of(&self, side: usize) -> Option<usize> {
        self.seats.iter().position(|seat| seat.side == side)
    }

    pub fn scores(&self) -> Option<&[i64]> {
        self.verdict.as_ref().map(|verdict| &verdict.scores[..])
    }

    /// The seats that have won the round, by the points that it gave.
    pub fn winners(&self) -> Vec<bool> {
        round_winners(&self.outcomes)
    }
}

/// A row of the standings: everything that a side has reached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// Rounds that were sung.
    pub played: usize,
    /// The others of these rounds, one by one: who was beaten, who drew, to whom it was lost.
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    /// Rounds that were won, alone or together with others.
    pub rounds_won: usize,
    pub points: usize,
    /// All scores together.
    pub scored: i64,
    /// All differences to the scores of the others.
    pub difference: i64,
}

/// Why a result does not count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRecorded {
    /// The contest is over.
    Over,
    /// Another round is open: this one has its result already.
    Round,
    /// The songs of the round are not drawn.
    Songs,
    /// The result is not one for exactly the singers of the round.
    Singers,
}

/// Everything about a contest that does not depend on its kind.
#[derive(Clone, Debug)]
pub struct Core {
    pub(super) kind: ContestKind,
    /// Id in the statistics. It stays when the contest goes on another day.
    pub id: String,
    /// Seconds since 1970.
    pub started: i64,
    pub people: Vec<Member>,
    pub sides: Vec<Side>,
    /// The rounds that were sung, the open one and the planned ones. The number of a round is
    /// its place in this list, and a round that was sung keeps it. Only a Challenge and Teams
    /// know all rounds from the start on.
    pub rounds: Vec<Round>,
    /// How many of them have a result.
    pub completed: usize,
    pub options: Options,
    /// What the songs of a round can be chosen by. Empty if the source is chosen for the whole
    /// contest.
    pub choices: Vec<Choice>,
    /// How it ended, if it is over.
    pub end: Option<SavedEnd>,
    /// Presentation only; never used by scheduling, media or scoring.
    pub presentation_ms: f64,
    /// Songs of the source that have a section for a medley.
    pub(super) medley_songs: usize,
    pub(super) deck: Deck,
    pub(super) seed: u64,
    pub(crate) rng: Lcg,
    pub(super) revision: u64,
}

impl Core {
    /// `sides` holds the members of each side, as places in the people.
    pub(crate) fn new(start: Start, sides: Vec<Vec<usize>>) -> Self {
        let side = |members| Side {
            name: String::new(),
            members,
            jokers: 0,
        };
        let people = start.people.into_iter();
        Self {
            kind: start.kind,
            id: stats::new_id(),
            started: stats::now(),
            people: people.map(|person| Member::new(person, 0)).collect(),
            sides: sides.into_iter().map(side).collect(),
            rounds: Vec::new(),
            completed: 0,
            options: start.options,
            choices: Vec::new(),
            end: None,
            presentation_ms: 0.0,
            medley_songs: start.medley_songs,
            deck: Deck::default(),
            seed: start.seed,
            rng: crate::rules::seeded(!start.seed),
            revision: 0,
        }
    }

    pub fn kind(&self) -> ContestKind {
        self.kind
    }

    /// Another number after every change that a saved state would show.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// A change during a song belongs to this contest, including after a restart.
    pub fn set_difficulty(&mut self, level: rsing_scoring::Difficulty) {
        if self.options.difficulty != level.as_str() {
            self.options.difficulty = level.as_str().into();
            self.changed();
        }
    }

    pub(crate) fn changed(&mut self) {
        self.revision += 1;
    }

    /// The round that is sung or comes next. None if the contest is over.
    pub fn current(&self) -> Option<&Round> {
        self.rounds.get(self.completed).filter(|_| !self.finished())
    }

    pub(super) fn open_round(&mut self) -> Option<&mut Round> {
        let open = !self.finished();
        self.rounds.get_mut(self.completed).filter(|_| open)
    }

    /// All of it was sung, somebody has ended it, or nobody is left to sing against. Only the
    /// kinds know when that is.
    pub fn finished(&self) -> bool {
        self.end.is_some()
    }

    /// Somebody ends the contest before its last round. The rounds that nobody has sung stay,
    /// so that the last page can say how many there were to be.
    pub fn end_now(&mut self) {
        if !self.finished() {
            self.end = Some(SavedEnd::Early);
            self.presentation_ms = 0.0;
            self.changed();
        }
    }

    /// The last round was sung, or nobody is left to sing against.
    pub(crate) fn complete(&mut self) {
        self.rounds.truncate(self.completed);
        self.end = Some(SavedEnd::Complete);
    }

    /// How much of it was sung, for the bar above the pages. A board and a bracket count what is
    /// decided, see [`super::Game::progress`].
    pub fn progress(&self) -> f32 {
        self.completed as f32 / self.rounds.len().max(1) as f32
    }

    pub fn name(&self, place: usize) -> &str {
        self.people.get(place).map_or("", Member::name)
    }

    /// Copy the team's name at the start. Later setup changes cannot rename a saved game.
    pub fn set_team_names(&mut self, names: &[String]) {
        if self.kind.limits().teams.is_none() {
            return;
        }
        let mut changed = false;
        for (i, side) in self.sides.iter_mut().enumerate() {
            let name = names.get(i).map_or("", |name| name.trim());
            if side.name != name {
                name.clone_into(&mut side.name);
                changed = true;
            }
        }
        if changed {
            self.changed();
        }
    }

    pub fn team_name(&self, side: usize) -> String {
        match self.sides.get(side) {
            Some(side) if !side.name.is_empty() => side.name.clone(),
            _ => crate::i18n::numbered("Team {n}", side + 1),
        }
    }

    /// The name of whoever sings on this seat of a round, or has sung there. Empty if nobody
    /// knows yet.
    pub fn singer_name(&self, number: usize, seat: usize) -> &str {
        let round = self.rounds.get(number);
        let singer = round.and_then(|round| round.seats.get(seat)?.singer);
        singer.map_or("", |place| &self.people[place].holder_at(number).name)
    }

    /// The names of everybody, by their place.
    pub fn names(&self) -> Vec<String> {
        let names = self.people.iter().map(|member| member.name().to_string());
        names.collect()
    }

    /// Everybody who holds a place now.
    pub fn persons(&self) -> Vec<Person> {
        let persons = self.people.iter().map(|member| member.person().clone());
        persons.collect()
    }

    /// The side that somebody sings for.
    pub fn side_of(&self, place: usize) -> Option<usize> {
        let sides = &self.sides;
        sides.iter().position(|side| side.members.contains(&place))
    }

    /// The members of a side who are in the room, in their order.
    pub fn present(&self, side: usize) -> Vec<usize> {
        let members = self.sides.get(side).map_or(&[][..], |side| &side.members);
        let here = |place: &&usize| self.people[**place].here();
        members.iter().filter(here).copied().collect()
    }

    /// Whether somebody of a side still takes part, in the room or not.
    pub fn active(&self, side: usize) -> bool {
        let mut members = self.sides[side].members.iter();
        members.any(|&place| self.people[place].takes_part())
    }

    /// The sides that still take part.
    pub fn active_sides(&self) -> Vec<usize> {
        let sides = 0..self.sides.len();
        sides.filter(|&side| self.active(side)).collect()
    }

    /// What the modes of the rounds to come depend on, with so many singers in each.
    pub(crate) fn conditions(&self, singers: usize) -> Conditions {
        let size = |side: &usize| {
            let members = self.sides[*side].members.iter();
            members
                .filter(|&&place| self.people[place].takes_part())
                .count()
        };
        Conditions {
            singers,
            team_size: self.active_sides().iter().map(size).max().unwrap_or(1),
            jokers: super::jokers_for_modes(self.kind, &self.options, self.rounds.len()),
            medley_songs: self.medley_songs,
            table: super::has_table(self.kind),
        }
    }

    /// Planned rounds whose mode the people of now cannot sing get another one: Team Singing
    /// without a team of two. The open round stays as it is.
    pub(crate) fn renew_modes(&mut self, singers: usize, bag: &mut Vec<Mode>) -> bool {
        let mut changed = false;
        let modes = self.options.playable_modes(self.conditions(singers));
        for number in self.completed + 1..self.rounds.len() {
            let mode = self.rounds[number].mode;
            if mode != Mode::Duel && !modes.contains(&mode) {
                let last = Some(self.rounds[number - 1].mode);
                let duels = self.options.duel_share;
                let mode = another_mode(&modes, duels, bag, last, &mut self.rng);
                self.rounds[number].mode = mode;
                changed = true;
                if mode.medley().is_some() {
                    self.rounds[number].jokers = 0;
                }
            }
        }
        changed
    }

    /// What the songs can be chosen by. The players choose only in a Challenge, and only if
    /// nothing is decided for all of it.
    pub fn offer_choices(
        &mut self,
        library: &[SongIndexEntry],
        playlists: Vec<(String, Vec<usize>)>,
    ) {
        self.choices = match self.options.source {
            Source::All if self.is_challenge() => super::choices(library, playlists),
            _ => Vec::new(),
        };
    }

    /// There whoever stands first in a round chooses where its song comes from, and has the
    /// jokers, which belong to the round. In other kinds they belong to the sides.
    pub fn is_challenge(&self) -> bool {
        matches!(self.kind, ContestKind::Single | ContestKind::League)
    }

    /// The first seat chooses in an ordinary Challenge round. Medleys have
    /// no picker. In a league the team is known even before it names a singer.
    pub fn song_picker(&self) -> Option<usize> {
        let round = self.current()?;
        if !self.is_challenge() || round.mode.medley().is_some() {
            return None;
        }
        Some(round.seats.first()?.side)
    }

    /// Jokers for another song in the open round. Where they belong to the sides, `payer` says
    /// which one of the round pays.
    pub fn jokers(&self, payer: Option<usize>) -> usize {
        let Some(round) = self.current() else {
            return 0;
        };
        if self.is_challenge() {
            return if self
                .song_picker()
                .is_some_and(|side| payer.is_none_or(|p| p == side))
            {
                round.jokers
            } else {
                0
            };
        }
        let payer = payer.filter(|&side| round.seat_of(side).is_some());
        payer.map_or(0, |side| self.sides[side].jokers)
    }

    pub(super) fn pay(&mut self, payer: Option<usize>) {
        if self.is_challenge() {
            if let Some(round) = self.open_round() {
                round.jokers = round.jokers.saturating_sub(1);
            }
        } else if let Some(side) = payer.and_then(|side| self.sides.get_mut(side)) {
            side.jokers = side.jokers.saturating_sub(1);
        }
    }

    /// Every song is drawn that the open round needs.
    pub fn ready(&self) -> bool {
        self.current().is_some_and(Round::ready)
    }

    /// The round can be sung: its songs are drawn, and every seat has a singer who is here.
    pub fn can_start(&self) -> bool {
        let sings = |seat: &Seat| seat.singer.is_some_and(|place| self.people[place].here());
        let round = self.current().filter(|round| round.ready());
        round.is_some_and(|round| round.seats.iter().all(sings))
    }

    /// The songs that the open round can draw from this shelf, or from the source.
    pub(crate) fn pool(&self, library: &[SongIndexEntry]) -> Vec<usize> {
        let Some(round) = self.current() else {
            return Vec::new();
        };
        let source = &self.options.source;
        let mut pool = if round.mode.medley().is_some() {
            source.medley_pool(library, None, self.options.medley_tagged)
        } else if let Some(shelf) = self.shelf() {
            shelf.songs.clone()
        } else {
            source.pool(library, None)
        };
        let held = self.held();
        pool.retain(|i| !held.contains(i) && round.songs.available(&self.deck, i));
        pool
    }

    /// Is there a replacement for the current song, regardless of who can pay?
    pub fn can_redraw(&self, library: &[SongIndexEntry]) -> bool {
        self.current().is_some_and(|round| {
            round.ready()
                && (!self.is_challenge() || self.song_picker().is_some())
                && round.songs.can_replace(round.mode, &self.pool(library))
        })
    }

    /// By what the songs of the open round are chosen.
    pub fn chosen_kind(&self) -> Option<&Choice> {
        self.choices.get(self.current()?.choice[0])
    }

    /// The songs that the open round is drawn from; none if the source decides it.
    pub fn shelf(&self) -> Option<&super::Shelf> {
        let round = self.current().filter(|r| r.mode.medley().is_none())?;
        self.chosen_kind()?.shelves.get(round.choice[1])
    }

    pub(crate) fn can_choose_source(&self) -> bool {
        self.choices.len() > 1
            && self
                .current()
                .is_some_and(|r| r.mode.medley().is_none() && r.song().is_none())
    }

    /// Choose the songs of the open round by something else: a place in
    /// [`Self::choices`], and one in its shelves.
    pub(crate) fn set_choice(&mut self, choice: [usize; 2]) {
        if !self.can_choose_source() {
            return;
        }
        if let Some(round) = self.open_round() {
            round.choice = choice;
            self.changed();
        }
    }

    /// What the song of a round was chosen by; empty without a choice.
    pub fn chosen_name(&self, round: usize) -> &str {
        let name = self.rounds.get(round).and_then(|round| {
            let [kind, shelf] = round.drawn_from;
            Some(self.choices.get(kind)?.shelves.get(shelf)?.name.as_str())
        });
        name.unwrap_or_default()
    }

    /// Whether a song can be asked for: the first one is free, and another one needs a joker.
    pub fn may_draw(&self, payer: Option<usize>) -> bool {
        let known = |round: &Round| round.stake != Stake::AnyField;
        self.current().is_some_and(known) && (!self.ready() || self.jokers(payer) > 0)
    }

    /// Songs that wait in other rounds for somebody who pauses.
    pub(super) fn held(&self) -> Vec<usize> {
        self.songs_beside(self.completed)
    }

    /// The songs of all rounds to come but this one.
    pub(super) fn songs_beside(&self, number: usize) -> Vec<usize> {
        let rounds = self.rounds.iter().enumerate().skip(self.completed);
        let others = rounds.filter(|(other, _)| *other != number);
        others.flat_map(|(_, round)| round.songs.all()).collect()
    }

    /// Draw a song. The first proposal is free, and every other one spends a joker. False if
    /// there is no other song: then the joker stays.
    pub(crate) fn draw(&mut self, pool: &[usize], random: f64, payer: Option<usize>) -> bool {
        if !self.may_draw(payer) {
            return false;
        }
        let held = self.held();
        let free = pool.iter().copied().filter(|song| !held.contains(song));
        let free: Vec<_> = free.collect();
        let spends = self.ready();
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return false;
        };
        if !round.songs.draw(round.mode, &self.deck, &free, random) {
            return false;
        }
        round.drawn_from = round.choice;
        if spends {
            self.pay(payer);
        }
        self.presentation_ms = 0.0;
        self.changed();
        true
    }

    /// Take back a song that cannot be played. Nobody is to blame, so the next draw is free.
    /// If the round has no such song, it is the last one that was drawn.
    pub fn discard(&mut self, song: Option<usize>) {
        let Some(round) = self.open_round() else {
            return;
        };
        let known = song.filter(|song| round.songs.all().contains(song));
        let song = known.or(round.song());
        round.songs.remove(song);
        self.deck.discard(song);
        self.presentation_ms = 0.0;
        self.changed();
    }

    /// All songs of the open round, for a medley with its surprises.
    pub fn round_songs(&mut self, pool: &[usize]) -> Vec<usize> {
        let mut rng = crate::rules::seeded(self.round_seed());
        let held = self.held();
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return Vec::new();
        };
        let known = round.songs.all().len();
        let free: Vec<_> = pool.iter().copied().filter(|i| !held.contains(i)).collect();
        let songs = round.songs.medley(round.mode, &free, &self.deck, &mut rng);
        if songs.len() != known {
            self.changed();
        }
        songs
    }

    /// Chance inside of the open round, another one for every attempt.
    pub fn round_seed(&self) -> u64 {
        let attempt = self.current().map_or(0, |round| round.attempt);
        self.seed
            .wrapping_mul(1_000)
            .wrapping_add(self.completed as u64)
            .wrapping_add(attempt << 48)
    }

    /// The song was interrupted, and the round is sung again with the same songs, singers and
    /// jokers.
    pub fn begin_again(&mut self) {
        if let Some(round) = self.open_round() {
            round.attempt += 1;
            self.changed();
        }
    }

    /// What the rules know of the singers before their round.
    pub fn entrants(&self) -> Vec<Entrant> {
        let Some(round) = self.current() else {
            return Vec::new();
        };
        let average = |seat: &Seat| self.people[seat.singer?].average;
        let averages: Vec<_> = round.seats.iter().map(average).collect();
        let handicap = if self.options.handicap {
            crate::rules::handicap(&averages)
        } else {
            vec![1.0; averages.len()]
        };
        let last = self.alone_last(round);
        let seats = round.seats.iter().enumerate();
        seats
            .map(|(i, seat)| Entrant {
                jokers: self.jokers(Some(seat.side)),
                last: last == Some(i),
                handicap: handicap[i],
                members: self.present(seat.side).len(),
            })
            .collect()
    }

    /// The seat of whoever stands alone behind all others of the round in the standings.
    fn alone_last(&self, round: &Round) -> Option<usize> {
        let standings = self.standings();
        let reached = |seat: &Seat| self.merit(&standings[seat.side]);
        let reached: Vec<_> = round.seats.iter().map(reached).collect();
        let least = reached.iter().min()?;
        let mut last = (0..reached.len()).filter(|&i| reached[i] == *least);
        last.next().filter(|_| last.next().is_none())
    }

    /// Who of a side sings when the microphone has gone on `turn` times: from the first singer
    /// on, through all who are here.
    pub fn member_at(&self, seat: usize, turn: usize) -> Option<usize> {
        let seat = self.current()?.seats.get(seat)?;
        let members = self.present(seat.side);
        let first = members.iter().position(|&m| Some(m) == seat.singer);
        members
            .get((first.unwrap_or(0) + turn) % members.len().max(1))
            .copied()
    }

    /// What this result gives, one for each singer. Nothing else decides about points.
    pub fn outcomes(&self, verdict: &Verdict) -> Vec<Outcome> {
        Scoring::of(self.kind).outcomes(verdict, self.options.points_by_score)
    }

    /// Who wears the crown after the last note: whoever would win the round alone.
    pub fn crown(&self, verdict: &Verdict) -> Option<usize> {
        only_winner(&self.outcomes(verdict))
    }

    /// Whether a song that somebody leaves counts with the points so far. Where one round
    /// decides about a field or a duel, it never does.
    pub fn counts_when_left(&self) -> bool {
        self.options.aborted_counts && super::has_table(self.kind)
    }

    /// Record how round `number` has ended. It counts only once, whoever asks again.
    pub(crate) fn record(&mut self, number: usize, verdict: Verdict) -> Result<usize, NotRecorded> {
        if number < self.completed {
            return Err(NotRecorded::Round);
        }
        let round = self.current().ok_or(NotRecorded::Over)?;
        if number != self.completed {
            return Err(NotRecorded::Round);
        }
        if !round.ready() {
            return Err(NotRecorded::Songs);
        }
        let singers = round.singers();
        let lengths = [
            singers.len(),
            verdict.scores.len(),
            verdict.winners.len(),
            verdict.ranks.len(),
            verdict.strengths.len(),
        ];
        if lengths.iter().any(|&length| length != round.seats.len()) {
            return Err(NotRecorded::Singers);
        }
        let outcomes = self.outcomes(&verdict);
        let round = &mut self.rounds[number];
        round.outcomes = outcomes;
        round.verdict = Some(verdict);
        self.deck.play(round.songs.all());
        if round.mode != Mode::TeamSinging {
            for place in singers {
                self.people[place].sung += 1;
            }
        }
        self.completed += 1;
        self.presentation_ms = 0.0;
        self.changed();
        Ok(number)
    }

    /// The rows of the standings, one for each side.
    pub fn standings(&self) -> Vec<Standing> {
        let mut standings = vec![Standing::default(); self.sides.len()];
        for round in &self.rounds[..self.completed] {
            let winners = round.winners();
            let scores = round.scores().unwrap_or_default();
            for (i, seat) in round.seats.iter().enumerate() {
                let (row, outcome) = (&mut standings[seat.side], &round.outcomes[i]);
                row.played += 1;
                row.wins += outcome.beaten;
                row.draws += outcome.drawn;
                row.losses += outcome.lost;
                row.rounds_won += usize::from(winners[i]);
                row.points += outcome.points;
                row.scored += scores[i];
                row.difference += outcome.difference;
            }
        }
        standings
    }

    /// What decides about the rank: the points, and in the Challenge then all differences.
    fn merit(&self, row: &Standing) -> (usize, i64) {
        match Scoring::of(self.kind) {
            Scoring::Pairs => (row.points, row.difference),
            Scoring::Places => (row.points, 0),
        }
    }

    /// The rank of every side in the standings, from 1 on. Equal sides share one, and can share
    /// the victory. A board and a bracket have other ranks, see [`super::Game::ranks`].
    pub fn ranks(&self) -> Vec<usize> {
        let standings = self.standings();
        let merits: Vec<_> = standings.iter().map(|row| self.merit(row)).collect();
        let better = |own| merits.iter().filter(|other| *other > own).count();
        merits.iter().map(|own| 1 + better(own)).collect()
    }

    pub fn rank(&self, side: usize) -> usize {
        self.ranks()[side]
    }

    /// The sides at the top of the standings; at the end they have won the contest. Without
    /// any point, nobody leads. See [`super::Game::leaders`] for all kinds.
    pub fn leaders(&self) -> Vec<usize> {
        if self.end == Some(SavedEnd::Early) {
            return Vec::new();
        }
        let (standings, ranks) = (self.standings(), self.ranks());
        let leads = |&side: &usize| ranks[side] == 1 && standings[side].points > 0;
        (0..self.sides.len()).filter(leads).collect()
    }

    /// The sides from the best to the last. Teams with equal points stand in the order of the
    /// points of all their songs. Whoever shares a rank stays in the order of the start.
    pub fn order(&self) -> Vec<usize> {
        let standings = self.standings();
        let mut order: Vec<_> = (0..self.sides.len()).collect();
        order.sort_by_key(|&side| {
            let row = &standings[side];
            let more = match Scoring::of(self.kind) {
                Scoring::Pairs => row.difference,
                Scoring::Places => row.scored,
            };
            std::cmp::Reverse((row.points, more))
        });
        order
    }
}

#[cfg(test)]
#[path = "core_tests.rs"]
pub(super) mod tests;
