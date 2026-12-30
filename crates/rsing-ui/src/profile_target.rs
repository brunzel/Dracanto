//! For whom the page of the profiles is open.

use crate::AppState;
use rsing_library::ContestKind;

/// Who gets the profile that somebody chooses. The page asks only this, and leads back to
/// where it was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileTarget {
    /// A slot in the setup of Sing.
    Sing(usize),
    /// A slot in the setup of a contest.
    Setup(ContestKind, usize),
    /// A place in the running contest. It touches no setup.
    Place(usize),
    /// The guest of Open Mic with this id.
    Guest(String),
    /// The statistics show the results of this person only.
    Filter,
}

impl ProfileTarget {
    /// The page that has asked and gets the answer.
    pub fn page(&self) -> AppState {
        match self {
            Self::Sing(_) => AppState::PlayerSelect,
            Self::Setup(ContestKind::Single, _) => AppState::ChallengeSetup,
            Self::Setup(..) | Self::Place(_) => AppState::Party,
            Self::Guest(_) => AppState::OpenMic,
            Self::Filter => AppState::Stats,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_leads_back_to_its_page() {
        let teams = ProfileTarget::Setup(ContestKind::Teams, 1);
        for (target, page) in [
            (ProfileTarget::Sing(0), AppState::PlayerSelect),
            (
                ProfileTarget::Setup(ContestKind::Single, 2),
                AppState::ChallengeSetup,
            ),
            (teams, AppState::Party),
            (ProfileTarget::Place(3), AppState::Party),
            (ProfileTarget::Guest("ada".into()), AppState::OpenMic),
            (ProfileTarget::Filter, AppState::Stats),
        ] {
            assert_eq!(target.page(), page, "{target:?}");
        }
    }
}
