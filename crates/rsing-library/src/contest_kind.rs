//! The five kinds of a contest, with the names that files and statistics know them by.
//! Open Mic is none of them: nobody wins it.

use std::ops::RangeInclusive;

use crate::settings::CHALLENGE_JOKERS_MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContestKind {
    /// The Challenge of single people: everybody against everybody.
    Single,
    /// The Challenge of teams.
    League,
    Teams,
    TicTacToe,
    Tournament,
}

/// How many can take part in a contest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Everybody together.
    pub people: RangeInclusive<usize>,
    /// None if everybody sings alone.
    pub teams: Option<RangeInclusive<usize>>,
    /// People of one team, or 1.
    pub members: RangeInclusive<usize>,
    /// Singers of one round, all at the same time. In a contest of teams each of them
    /// sings for another team.
    pub singers: RangeInclusive<usize>,
}

impl ContestKind {
    /// Only a tournament with a new draw after each phase can have more.
    pub const KNOCKOUT_MAX: usize = 16;

    pub const ALL: [Self; 5] = [
        Self::Single,
        Self::League,
        Self::Teams,
        Self::TicTacToe,
        Self::Tournament,
    ];

    /// Text of the catalog, shared by the game and the tables of the statistics.
    pub fn title(self) -> &'static str {
        match self {
            Self::Single => "Everybody against everybody",
            Self::League => "League",
            Self::Teams => "Teams",
            Self::TicTacToe => "Tic Tac Toe",
            Self::Tournament => "Tournament",
        }
    }

    /// Name in the statistics, the settings and the files. It never changes.
    pub fn code(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::League => "league",
            Self::Teams => "teams",
            Self::TicTacToe => "tic_tac_toe",
            Self::Tournament => "tournament",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    /// Jokers for another song that can be chosen, and how many there are at first: for each
    /// round of a Challenge, and otherwise for each team or person. None in Teams, where the
    /// rounds decide the number.
    pub fn jokers(self) -> Option<(RangeInclusive<usize>, usize)> {
        match self {
            Self::Single | Self::League => Some((0..=CHALLENGE_JOKERS_MAX as usize, 5)),
            Self::Teams => None,
            Self::TicTacToe => Some((0..=9, 5)),
            Self::Tournament => Some((0..=5, 3)),
        }
    }

    pub fn limits(self) -> Limits {
        let limits = |people, teams, members, singers| Limits {
            people,
            teams,
            members,
            singers,
        };
        match self {
            Self::Single => limits(2..=24, None, 1..=1, 2..=6),
            // The other teams need somebody, too.
            Self::League => limits(2..=24, Some(2..=8), 1..=23, 2..=6),
            Self::Teams => limits(2..=30, Some(2..=3), 1..=10, 2..=3),
            Self::TicTacToe => limits(2..=20, Some(2..=2), 1..=10, 2..=2),
            Self::Tournament => limits(3..=32, None, 1..=1, 2..=6),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{PARTY_TEAMS_MAX, PARTY_TEAMS_MIN, PARTY_TEAM_SIZE_MAX};

    #[test]
    fn every_kind_is_found_by_its_code() {
        for kind in ContestKind::ALL {
            assert_eq!(ContestKind::from_code(kind.code()), Some(kind));
        }
        for unknown in ["", "party", "challenge", "open_mic", "Single"] {
            assert_eq!(ContestKind::from_code(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn the_limits_fit_each_other() {
        for kind in ContestKind::ALL {
            let limits = kind.limits();
            let sides = limits.teams.clone().unwrap_or(limits.people.clone());
            let least = sides.start() * limits.members.start();
            assert!(least <= *limits.people.start(), "{kind:?}");
            let most = sides.end() * limits.members.end();
            assert!(*limits.people.end() <= most, "{kind:?}");
            // Nobody sings against people of the own team.
            assert!(limits.singers.end() <= sides.end(), "{kind:?}");
            // The largest team leaves somebody for the others.
            let others = (sides.start() - 1) * limits.members.start();
            assert!(limits.members.end() + others <= *limits.people.end());
        }
    }

    #[test]
    fn the_usual_jokers_can_be_chosen() {
        for kind in ContestKind::ALL {
            match kind.jokers() {
                Some((all, usual)) => assert!(all.contains(&usual), "{kind:?}"),
                None => assert_eq!(kind, ContestKind::Teams),
            }
        }
    }

    /// The setup of today reads its limits from the settings.
    #[test]
    fn teams_have_the_limits_of_the_settings() {
        let limits = ContestKind::Teams.limits();
        assert_eq!(limits.teams, Some(PARTY_TEAMS_MIN..=PARTY_TEAMS_MAX));
        assert_eq!(limits.members, 1..=PARTY_TEAM_SIZE_MAX as usize);
        let everybody = PARTY_TEAMS_MAX * PARTY_TEAM_SIZE_MAX as usize;
        assert_eq!(limits.people, PARTY_TEAMS_MIN..=everybody);
    }
}
