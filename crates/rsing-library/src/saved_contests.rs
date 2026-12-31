//! Contests that go on another day, as they lie in their files.
//!
//! These are plain data without any rule. The game makes them from a contest and a contest
//! from them. A song is known by the key of its chart and by its names, a source and a shelf
//! by their names, and a mode by its code: places in the library and in lists change. People
//! are never called by a place in a list of today either, but by their place in the contest.
//!
//! A name that this version does not know is left out, and everything else stays: an unknown
//! source means all songs, for example. Codes of modes are only kept here. Whoever makes a
//! contest from them leaves out the ones that do not exist.
//!
//! [`crate::saved_states`] writes and reads the files.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

pub use crate::playlists::PlaylistSong as SavedSong;
use crate::saved_states::{Found, Keep};
use crate::stats::Holder;
use crate::ContestKind;

/// The file of a contest, for [`crate::saved_states::Keeper`].
pub fn file_of(kind: ContestKind) -> String {
    format!("contests/{}.json", kind.code())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedContest {
    /// Id of the contest in the statistics.
    pub id: String,
    /// Seconds since 1970, as in the statistics.
    pub started: i64,
    pub saved_at: i64,
    /// Everybody who takes part or did so, by their place.
    pub people: Vec<SavedMember>,
    /// Who competes: teams, or single people who are a side of their own.
    pub sides: Vec<SavedSide>,
    /// The rounds that were sung, the open one and the planned ones.
    pub rounds: Vec<SavedRound>,
    /// How many of them have a result.
    pub completed: usize,
    pub options: SavedOptions,
    pub deck: SavedDeck,
    pub seed: u64,
    /// Where the stream of chance has got to.
    pub rng: u64,
    /// Set when it is over. The file stays until somebody has seen the final standings.
    #[serde(default)]
    pub end: Option<SavedEnd>,
    pub plan: SavedPlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMember {
    /// All who had the place, one after the other. The last one has it now.
    pub holders: Vec<Holder>,
    #[serde(default, deserialize_with = "known")]
    pub presence: Presence,
    /// How many songs were sung from this place.
    #[serde(default)]
    pub sung: usize,
    /// So many songs count as sung for somebody who joined a team later.
    #[serde(default)]
    pub head_start: usize,
}

impl SavedMember {
    pub fn name(&self) -> &str {
        self.holders.last().map_or("", |last| &last.person.name)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    #[default]
    Here,
    /// Not in the room today, with everything kept.
    Paused,
    /// Gone for good. The points stay in the table.
    Out,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSide {
    /// The chosen team name. An empty name leaves the team number to the UI.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Places in [`SavedContest::people`].
    pub members: Vec<usize>,
    /// Jokers that the side has left, if they do not belong to the round.
    #[serde(default)]
    pub jokers: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRound {
    /// Code of the mode. Empty until it is known: on a board the singers are drawn before
    /// somebody chooses the field.
    pub mode: String,
    /// One for each microphone.
    pub seats: Vec<SavedSeat>,
    #[serde(default)]
    pub songs: SavedSongs,
    /// Jokers that the round has left, if they do not belong to the sides.
    #[serde(default)]
    pub jokers: usize,
    /// What the next song is drawn from, and what the last one was drawn from.
    #[serde(default)]
    pub choice: SavedChoice,
    #[serde(default)]
    pub drawn_from: SavedChoice,
    #[serde(default)]
    pub verdict: Option<SavedVerdict>,
    /// What the round gave for the table, one for each seat.
    #[serde(default)]
    pub points: Vec<usize>,
    /// Raised when the round begins again, so that chance is another one.
    #[serde(default)]
    pub attempt: u64,
    /// The field, duel or tournament group that it is about. None on a board
    /// also for the duel that decides about all of it.
    #[serde(default)]
    pub decides: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSeat {
    /// Place in [`SavedContest::sides`].
    pub side: usize,
    /// Who sings, by the place in [`SavedContest::people`]; none until it is chosen.
    pub singer: Option<usize>,
}

/// The songs of one round: one, or several for a medley.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSongs {
    pub drawn: Vec<SavedSong>,
    /// The rest of a medley, which nobody has seen.
    pub surprises: Vec<SavedSong>,
    /// What was offered before and is not offered again.
    pub offered: Vec<SavedSong>,
}

/// What the songs of a round are chosen by. The standard is all songs, also for a kind that
/// this version does not know or a shelf that is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedChoice {
    /// Code of the kind, such as `decade`; empty for all songs.
    pub by: String,
    /// The name of the shelf; empty for the songs that do not say what they are chosen by.
    pub shelf: String,
}

/// How a round ended, one value for each seat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedVerdict {
    pub winners: Vec<bool>,
    pub ranks: Vec<usize>,
    pub scores: Vec<i64>,
    pub marks: Option<Vec<u32>>,
    pub strengths: Vec<Option<i64>>,
    pub unchanged: bool,
}

/// The rules that were chosen before the start. What is missing has the standard value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedOptions {
    /// Codes of the modes. Without any, every round is a normal duel.
    pub modes: Vec<String>,
    /// Share of normal duels in percent.
    pub duel_share: i64,
    /// Jokers at the start.
    pub jokers: usize,
    pub handicap: bool,
    pub drawn_pairs: bool,
    pub aborted_counts: bool,
    pub points_by_score: bool,
    pub medley_tagged: bool,
    /// The teams choose who sings; otherwise chance does.
    pub choose_singers: bool,
    /// Code of the difficulty.
    pub difficulty: String,
    #[serde(deserialize_with = "known")]
    pub source: SavedSource,
}

impl Default for SavedOptions {
    fn default() -> Self {
        let settings = crate::Settings::default();
        Self {
            modes: Vec::new(),
            duel_share: settings.duel_share,
            jokers: settings.challenge_jokers as usize,
            handicap: settings.contest_handicap,
            drawn_pairs: settings.drawn_pairs,
            aborted_counts: settings.aborted_counts,
            points_by_score: settings.points_by_score,
            medley_tagged: settings.medley_tagged,
            choose_singers: false,
            difficulty: crate::DEFAULT_DIFFICULTY.to_string(),
            source: SavedSource::All,
        }
    }
}

/// Where the songs come from, by its name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedSource {
    #[default]
    All,
    Folder(String),
    Playlist(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedDeck {
    /// Songs that were sung and wait until all others had their turn.
    pub played: Vec<SavedSong>,
    /// Songs that could not be played.
    pub broken: Vec<SavedSong>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedEnd {
    Complete,
    /// Somebody has ended it before its last round.
    Early,
}

/// What only one kind of a contest knows. The name of the kind stands beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SavedPlan {
    Single(SavedTable),
    League(SavedTable),
    /// All rounds are planned, and every team sings in each of them.
    Teams,
    TicTacToe(SavedBoard),
    Tournament(SavedBracket),
    Groups(SavedGroups),
}

/// Everybody against everybody.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTable {
    /// Singers in each round to come.
    pub at_once: usize,
    /// Codes of the modes that added rounds get before one comes a second time.
    #[serde(default)]
    pub bag: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBoard {
    /// 3, 4 or 5 fields in each direction.
    pub size: usize,
    /// Row after row.
    pub fields: Vec<SavedField>,
    /// The side that chooses the next field.
    pub turn: usize,
    /// The modes are shown only after the choice.
    #[serde(default)]
    pub hidden_modes: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedField {
    /// Code of the mode.
    pub mode: String,
    /// The side that has won it.
    #[serde(default)]
    pub owner: Option<usize>,
    /// A round here had not exactly one winner, so it is a normal duel now.
    #[serde(default)]
    pub plain: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBracket {
    /// The sides from top to bottom, with a gap for every bye: 4, 8 or 16.
    pub slots: Vec<Option<usize>>,
    /// The same for the consolation round, as soon as it is drawn.
    #[serde(default)]
    pub consolation_slots: Vec<Option<usize>>,
    /// All duels: the stages in the order in which they are sung, and each of them from top to
    /// bottom, so that the place tells where the winner goes. Inside a stage another duel can
    /// come first, which only the rounds know.
    pub duels: Vec<SavedDuel>,
    #[serde(default)]
    pub third_place: bool,
    #[serde(default)]
    pub best_of_three: bool,
    #[serde(default)]
    pub consolation: bool,
    /// Codes of the modes that the next duels get before one comes a second time.
    #[serde(default)]
    pub bag: Vec<String>,
}

/// One draw for every phase of a group tournament, in the same slot as a bracket.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGroups {
    pub at_once: usize,
    pub groups: Vec<SavedGroup>,
    #[serde(default)]
    pub bag: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGroup {
    /// Both start at one. Numbering starts again after each draw.
    pub phase: usize,
    pub number: usize,
    /// Original draw, even if somebody has since left.
    pub sides: Vec<usize>,
    pub quota: usize,
    /// Also includes people who are through before a tie is broken.
    pub qualified: Vec<usize>,
    /// Only those still competing for a place across the cutoff.
    pub tiebreak: Vec<usize>,
    pub finale: bool,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedDuel {
    pub stage: Stage,
    /// It belongs to the consolation round.
    #[serde(default)]
    pub consolation: bool,
    /// None for a bye, or for somebody who is not known yet.
    pub sides: [Option<usize>; 2],
    /// Songs that each of them has won.
    #[serde(default)]
    pub wins: [usize; 2],
    /// The side that goes on. It can be known without a song.
    #[serde(default)]
    pub winner: Option<usize>,
    /// Both have left. Nobody goes on, and the place in the next stage is like a bye.
    #[serde(default)]
    pub deserted: bool,
}

impl SavedDuel {
    /// Whether nobody has won it yet, and somebody still can.
    pub fn open(&self) -> bool {
        self.winner.is_none() && !self.deserted
    }
}

/// The stages of a bracket. The consolation round has the same names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    RoundOf16,
    Quarterfinal,
    Semifinal,
    ThirdPlace,
    Final,
}

impl Stage {
    pub const ALL: [Self; 5] = [
        Self::RoundOf16,
        Self::Quarterfinal,
        Self::Semifinal,
        Self::ThirdPlace,
        Self::Final,
    ];

    /// Name in the statistics, the same as in the files.
    pub fn code(self) -> &'static str {
        match self {
            Self::RoundOf16 => "round_of16",
            Self::Quarterfinal => "quarterfinal",
            Self::Semifinal => "semifinal",
            Self::ThirdPlace => "third_place",
            Self::Final => "final",
        }
    }
}

/// A saved state in a few words: all that a card needs to know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// None for an evening of Open Mic, which is no contest.
    pub kind: Option<ContestKind>,
    /// The names of all who still take part.
    pub people: Vec<String>,
    pub state: SummaryState,
    pub saved_at: i64,
}

impl Summary {
    /// What the card of `kind` says about its file. None if there is no file.
    pub fn of(kind: ContestKind, found: &Found<SavedContest>) -> Option<Self> {
        let unusable = |state| Self {
            kind: Some(kind),
            people: Vec::new(),
            state,
            saved_at: 0,
        };
        match found {
            Found::Nothing => None,
            Found::State(contest) => Some(contest.summary()),
            Found::Newer => Some(unusable(SummaryState::Newer)),
            Found::Broken(_) => Some(unusable(SummaryState::Broken)),
        }
    }
}

/// How far it has got, in the words of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryState {
    /// The round that comes next, from 1 on.
    Round {
        round: usize,
        of: usize,
    },
    Fields {
        taken: usize,
        of: usize,
    },
    Stage {
        stage: Stage,
        consolation: bool,
    },
    Groups {
        phase: usize,
        number: usize,
        finale: bool,
        tiebreak: bool,
    },
    /// Songs of an evening that has no end of its own.
    Songs(usize),
    /// Only the final standings are left to see.
    Finished,
    /// A later version has written it. Only a new one can begin.
    Newer,
    /// The file cannot be read. Only a new one can begin.
    Broken,
}

impl SavedContest {
    pub fn kind(&self) -> ContestKind {
        match self.plan {
            SavedPlan::Single(_) => ContestKind::Single,
            SavedPlan::League(_) => ContestKind::League,
            SavedPlan::Teams => ContestKind::Teams,
            SavedPlan::TicTacToe(_) => ContestKind::TicTacToe,
            SavedPlan::Tournament(_) | SavedPlan::Groups(_) => ContestKind::Tournament,
        }
    }

    pub fn summary(&self) -> Summary {
        let here = |member: &&SavedMember| member.presence != Presence::Out;
        let people = self.people.iter().filter(here);
        Summary {
            kind: Some(self.kind()),
            people: people.map(|member| member.name().to_string()).collect(),
            state: self.state(),
            saved_at: self.saved_at,
        }
    }

    fn state(&self) -> SummaryState {
        let state = match &self.plan {
            _ if self.end.is_some() => None,
            SavedPlan::TicTacToe(board) => Some(SummaryState::Fields {
                taken: board.fields.iter().filter(|f| f.owner.is_some()).count(),
                of: board.fields.len(),
            }),
            SavedPlan::Tournament(bracket) => {
                let open = self.rounds.get(self.completed);
                let open = open.and_then(|round| bracket.duels.get(round.decides?));
                let next = || bracket.duels.iter().find(|duel| duel.open());
                open.or_else(next).map(|duel| SummaryState::Stage {
                    stage: duel.stage,
                    consolation: duel.consolation,
                })
            }
            SavedPlan::Groups(plan) => {
                let open = self.rounds.get(self.completed);
                let group = open.and_then(|round| plan.groups.get(round.decides?));
                group.map(|group| SummaryState::Groups {
                    phase: group.phase,
                    number: group.number,
                    finale: group.finale,
                    tiebreak: !group.tiebreak.is_empty(),
                })
            }
            SavedPlan::Single(_) | SavedPlan::League(_) | SavedPlan::Teams => {
                let open = self.completed < self.rounds.len();
                open.then_some(SummaryState::Round {
                    round: self.completed + 1,
                    of: self.rounds.len(),
                })
            }
        };
        state.unwrap_or(SummaryState::Finished)
    }

    /// Everything that is counted by places, so that nothing points beside its list. The
    /// rules are not looked at: they belong to the kinds.
    fn places(&self) -> Result<(), &'static str> {
        let holds = |right: bool, wrong| if right { Ok(()) } else { Err(wrong) };
        let side = |side: &usize| *side < self.sides.len();
        let sides = |sides: &[Option<usize>]| sides.iter().flatten().all(side);
        let held = self.people.iter().all(|member| !member.holders.is_empty());
        holds(held, "a place without anybody")?;
        let person = |place: &usize| *place < self.people.len();
        let members = self.sides.iter().flat_map(|side| &side.members).all(person);
        holds(members, "a member who is not there")?;
        holds(self.completed <= self.rounds.len(), "too many results")?;
        for (number, round) in self.rounds.iter().enumerate() {
            let seats = round.seats.len();
            let known = |seat: &SavedSeat| side(&seat.side) && seat.singer.iter().all(person);
            holds(round.seats.iter().all(known), "a singer who is not there")?;
            let of = match &self.plan {
                SavedPlan::TicTacToe(board) => board.fields.len(),
                SavedPlan::Tournament(bracket) => bracket.duels.len(),
                SavedPlan::Groups(plan) => plan.groups.len(),
                _ => 0,
            };
            let decides = round.decides.is_none_or(|place| place < of);
            holds(decides, "a round about nothing")?;
            let Some(verdict) = &round.verdict else {
                holds(number >= self.completed, "a round without its result")?;
                continue;
            };
            holds(number < self.completed, "a result that does not count")?;
            let lengths = [
                verdict.winners.len(),
                verdict.ranks.len(),
                verdict.scores.len(),
                verdict.strengths.len(),
                verdict.marks.as_ref().map_or(seats, Vec::len),
                round.points.len(),
            ];
            let complete = lengths.iter().all(|&length| length == seats);
            holds(complete, "a result without some of its singers")?;
        }
        match &self.plan {
            SavedPlan::TicTacToe(board) => {
                let square = board.size.checked_mul(board.size);
                holds(square == Some(board.fields.len()), "a board with gaps")?;
                let owners: Vec<_> = board.fields.iter().map(|field| field.owner).collect();
                let known = sides(&owners) && side(&board.turn);
                holds(known, "a field of nobody")
            }
            SavedPlan::Tournament(bracket) => {
                let slots = sides(&bracket.slots) && sides(&bracket.consolation_slots);
                let known = |duel: &SavedDuel| sides(&duel.sides) && sides(&[duel.winner]);
                let known = slots && bracket.duels.iter().all(known);
                holds(known, "a duel of nobody")
            }
            SavedPlan::Groups(plan) => {
                let known = |group: &SavedGroup| {
                    group.sides.iter().all(side)
                        && group
                            .qualified
                            .iter()
                            .chain(&group.tiebreak)
                            .all(|side| group.sides.contains(side))
                };
                holds(plan.groups.iter().all(known), "a group of nobody")?;
                let fits = |round: &SavedRound| {
                    let Some(group) = round.decides.and_then(|at| plan.groups.get(at)) else {
                        return false;
                    };
                    round
                        .seats
                        .iter()
                        .all(|seat| group.sides.contains(&seat.side))
                };
                holds(self.rounds.iter().all(fits), "a round outside its group")
            }
            _ => Ok(()),
        }
    }
}

impl Keep for SavedContest {
    const VERSION: u64 = 1;

    fn check(&self) -> Result<(), String> {
        self.places().map_err(|wrong| wrong.to_string())
    }
}

/// The value, or the standard one instead of a name that this version does not know.
fn known<'de, D, T>(file: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(file)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[cfg(test)]
#[path = "saved_contests_tests.rs"]
mod tests;
