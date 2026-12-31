//! What the statistics are told of a contest, as plain data.
//!
//! A *place* is a row of the table: one person at a time holds it, and another one may take it
//! over. The points stay with the place, and every song stays with whoever sang it. The number
//! of a round is its place in the list of all rounds that were started, from 0 on. It only
//! grows, and a round that was interrupted keeps its number.

use serde::{Deserialize, Serialize};

use super::Person;
use crate::saved_contests::Stage;
use crate::ContestKind;

/// Somebody who holds a place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holder {
    /// The number of the first round that is theirs. The next holder ends it.
    pub since: usize,
    pub person: Person,
}

/// A contest that begins, or one that goes on. The same id again brings the number of rounds
/// and the places up to date. A saved state also tells where to resume.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContestStart {
    pub id: String,
    pub kind: ContestKind,
    pub started: i64,
    /// First round not yet sung in the saved state. A newer round stays in the history
    /// but no longer belongs to the contest. None keeps the entire existing list.
    pub resume_at: Option<usize>,
    /// Rounds altogether. None if only the contest itself can tell how many there will be.
    pub planned: Option<usize>,
    /// The names of the teams, without a text for one that is called by its number. Empty if
    /// everybody sings alone.
    pub teams: Vec<String>,
    pub places: Vec<ContestPlace>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContestPlace {
    pub team: Option<usize>,
    /// All who had the place, one after the other. The last one has it now.
    pub holders: Vec<Holder>,
}

/// Places that change hands before a round, and new ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContestPeople {
    pub contest: String,
    /// The number of the first round that is sung after it.
    pub since: usize,
    /// Rounds altogether from now on: they become more or fewer with the people.
    pub planned: Option<usize>,
    pub places: Vec<PlaceChange>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceChange {
    pub place: usize,
    pub team: Option<usize>,
    /// None if nobody takes over the place of somebody who has left.
    pub person: Option<Person>,
}

/// How a round of a contest ended. It comes with the scores of its song, or alone for a
/// medley, which leaves no scores. What stands in the table is stored and never computed
/// again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestRound {
    /// Id of the contest.
    pub contest: String,
    pub number: usize,
    /// Code of the mode.
    pub mode: String,
    /// What the song was chosen by; empty without a choice.
    pub category: String,
    /// Code of a [`RoundStage`]. None in a contest with a table.
    pub stage: Option<String>,
    /// Jokers that are left. None if they belong to the teams or people instead of the round.
    pub jokers: Option<usize>,
    pub ended: i64,
    /// One for each microphone, in the order of the scores.
    pub singers: Vec<ContestSinger>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestSinger {
    /// If a whole team shares the microphone, the first one of them who sang.
    pub place: usize,
    /// The points that counted by the rule of the mode.
    pub points: i64,
    /// Hits or thousand marks, for the modes that count them.
    pub marks: Option<u32>,
    /// How many of the others were beaten, how many drew, and to how many it was lost. A pair
    /// that did not fulfill the rule of the mode is lost for both.
    pub beaten: usize,
    pub drawn: usize,
    pub lost: usize,
    /// What the round gave for the table.
    pub award: usize,
    /// The sum of all differences to the points of the others.
    pub difference: i64,
}

/// What a round on a board or in a bracket is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundStage {
    /// A field, row after row, from 0 on.
    Field(usize),
    /// The whole board.
    Board,
    Group {
        phase: usize,
        number: usize,
    },
    Duel {
        stage: Stage,
        consolation: bool,
    },
}

impl RoundStage {
    const FIELD: &str = "field:";
    const CONSOLATION: &str = "consolation:";

    pub fn code(self) -> String {
        match self {
            Self::Field(at) => format!("{}{at}", Self::FIELD),
            Self::Board => "board".into(),
            Self::Group { phase, number } => format!("group:{phase}:{number}"),
            Self::Duel { stage, consolation } => {
                let beside = if consolation { Self::CONSOLATION } else { "" };
                format!("{beside}{}", stage.code())
            }
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        if code == "board" {
            return Some(Self::Board);
        }
        if let Some(field) = code.strip_prefix(Self::FIELD) {
            return field.parse().ok().map(Self::Field);
        }
        if let Some(group) = code.strip_prefix("group:") {
            let (phase, number) = group.split_once(':')?;
            let (phase, number) = (phase.parse().ok()?, number.parse().ok()?);
            return (phase > 0 && number > 0).then_some(Self::Group { phase, number });
        }
        let name = code.strip_prefix(Self::CONSOLATION);
        let stage = |stage: &Stage| stage.code() == name.unwrap_or(code);
        Stage::ALL.into_iter().find(stage).map(|stage| Self::Duel {
            stage,
            consolation: name.is_some(),
        })
    }
}

/// A contest that pauses, goes on or ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContestState {
    pub contest: String,
    pub status: ContestStatus,
    pub at: i64,
    /// The final rank of every place and of every team. Empty as long as nobody has won.
    pub ranks: Vec<usize>,
    pub team_ranks: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContestStatus {
    InProgress,
    Paused,
    Completed,
    /// Ended before its last round: a win for nobody.
    Aborted,
}

impl ContestStatus {
    pub const ALL: [Self; 4] = [
        Self::InProgress,
        Self::Paused,
        Self::Completed,
        Self::Aborted,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::InProgress => "in_progress",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Aborted => "aborted",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.code() == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stage_of_a_round_is_found_by_its_code() {
        let duel = |stage| [false, true].map(|consolation| RoundStage::Duel { stage, consolation });
        let duels = Stage::ALL.into_iter().flat_map(duel);
        let fields = [
            RoundStage::Group {
                phase: 2,
                number: 1,
            },
            RoundStage::Field(0),
            RoundStage::Field(24),
            RoundStage::Board,
        ];
        for stage in duels.chain(fields) {
            assert_eq!(RoundStage::from_code(&stage.code()), Some(stage));
        }
        for unknown in ["", "field:", "field:x", "consolation:", "consolation:board"] {
            assert_eq!(RoundStage::from_code(unknown), None, "{unknown}");
        }
        // The files of the contests use the same names.
        for stage in Stage::ALL {
            let name = serde_json::to_string(&stage).unwrap();
            assert_eq!(name, format!("\"{}\"", stage.code()));
        }
    }
}
