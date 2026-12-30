//! An evening of Open Mic that goes on another day, as it lies in its file.
//!
//! Like the contests in [`crate::saved_contests`], this is plain data without any rule. A
//! guest is known by the id of the phone, because two phones never have the same one, and a
//! song by the key of its chart and by its names.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::saved_contests::{SavedSong, Summary, SummaryState};
use crate::saved_states::{Found, Keep};

/// The file, for [`crate::saved_states::Keeper`]. It lies beside the ones of the phones.
pub const FILE: &str = "phones/evening.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedEvening {
    /// Seconds since 1970.
    pub saved_at: i64,
    /// How many rounds are sung. None is an open end.
    #[serde(default)]
    pub rounds: Option<usize>,
    #[serde(default)]
    pub played: usize,
    #[serde(default)]
    pub standings: Vec<SavedStanding>,
    pub party: SavedParty,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedStanding {
    pub name: String,
    pub songs: usize,
    pub total: i64,
    pub best: i64,
    #[serde(default)]
    pub best_song: String,
}

/// Who is there, and what they want to sing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedParty {
    pub guests: Vec<SavedGuest>,
    /// How many people without a phone got an id so far.
    pub entered: u64,
    /// The groups and the single wishes, in the order of the first wish.
    pub wishes: Vec<SavedWish>,
    /// What was sung to the end, and how often.
    pub sung: Vec<(SavedSong, u32)>,
    /// How many groups have sung to the end, and at which of them a guest sang last.
    pub turn: u64,
    pub turns: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGuest {
    pub id: String,
    /// The name of tonight. It has a number if somebody else had it before.
    pub name: String,
    /// The name as this person has written it.
    #[serde(default)]
    pub signed: String,
    /// Has a phone. The organizer has entered the others.
    pub phone: bool,
    #[serde(default)]
    pub organizer: bool,
    /// The microphone of the computer that this person takes.
    #[serde(default)]
    pub microphone: Option<(String, i64)>,
    /// The id of the profile that gets the results.
    #[serde(default)]
    pub profile: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWish {
    /// One song, or several for a medley.
    pub songs: Vec<SavedSong>,
    /// In the order in which they came.
    pub singers: Vec<SavedSinger>,
    /// The guest who sings also without others.
    #[serde(default)]
    pub alone: Option<String>,
    /// Wishes with a number go before all others, and the highest one first.
    #[serde(default)]
    pub first: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSinger {
    /// Id of the guest.
    pub guest: String,
    /// How long this person has waited.
    #[serde(default)]
    pub waited_ms: u64,
}

impl SavedEvening {
    /// Whether nothing would be lost without it.
    pub fn is_empty(&self) -> bool {
        self.played == 0 && self.standings.is_empty() && self.party.wishes.is_empty()
    }

    pub fn summary(&self) -> Summary {
        let guests = self.party.guests.iter();
        Summary {
            kind: None,
            people: guests.map(|guest| guest.name.clone()).collect(),
            state: SummaryState::Songs(self.played),
            saved_at: self.saved_at,
        }
    }

    /// What the card says about the file. None if there is none.
    pub fn summary_of(found: &Found<Self>) -> Option<Summary> {
        let unusable = |state| Summary {
            kind: None,
            people: Vec::new(),
            state,
            saved_at: 0,
        };
        match found {
            Found::Nothing => None,
            Found::State(evening) => Some(evening.summary()),
            Found::Newer => Some(unusable(SummaryState::Newer)),
            Found::Broken(_) => Some(unusable(SummaryState::Broken)),
        }
    }
}

impl Keep for SavedEvening {
    const VERSION: u64 = 1;

    /// Two guests with one id would sing for each other. Everything else that is wrong can be
    /// left out.
    fn check(&self) -> Result<(), String> {
        let mut known = HashSet::new();
        let mut ids = self.party.guests.iter().map(|guest| &guest.id);
        match ids.all(|id| !id.is_empty() && known.insert(id)) {
            true => Ok(()),
            false => Err("two guests with one id".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved_states::Keeper;

    fn evening() -> SavedEvening {
        let song = |title: &str| SavedSong {
            key: title.to_lowercase(),
            artist: "Artist".into(),
            title: title.into(),
        };
        let guest = |id: &str, phone| SavedGuest {
            id: id.into(),
            name: format!("Name of {id}"),
            phone,
            ..Default::default()
        };
        let singer = |id: &str, waited_ms| SavedSinger {
            guest: id.into(),
            waited_ms,
        };
        SavedEvening {
            saved_at: 1_798_000_000,
            rounds: Some(15),
            played: 12,
            standings: vec![SavedStanding {
                name: "Name of a".into(),
                songs: 2,
                total: 12_000,
                best: 7_000,
                best_song: "One".into(),
            }],
            party: SavedParty {
                guests: vec![guest("a", true), guest("singer 1", false)],
                entered: 1,
                wishes: vec![SavedWish {
                    songs: vec![song("One"), song("Two")],
                    singers: vec![singer("a", 61_000), singer("singer 1", 5)],
                    alone: Some("a".into()),
                    first: 3,
                }],
                sung: vec![(song("One"), 2)],
                turn: 12,
                turns: [("a".to_string(), 11)].into(),
            },
        }
    }

    #[test]
    fn an_evening_comes_back_from_its_file_as_it_was() {
        let home = tempfile::tempdir().unwrap();
        let keeper = Keeper::new(home.path().to_path_buf());
        assert_eq!(
            SavedEvening::summary_of(&keeper.load(FILE)),
            None,
            "no file"
        );
        keeper.save(FILE, &evening());
        assert_eq!(keeper.load(FILE), Found::State(evening()));
        let summary = SavedEvening::summary_of(&keeper.load(FILE)).unwrap();
        assert_eq!(summary.kind, None);
        assert_eq!(summary.state, SummaryState::Songs(12));
        assert_eq!(summary.people, ["Name of a", "Name of singer 1"]);
        keeper.delete::<SavedEvening>(FILE);
        assert_eq!(keeper.load::<SavedEvening>(FILE), Found::Nothing);
    }

    #[test]
    fn a_file_that_nobody_can_use_is_told_as_such() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join(FILE);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let state = |text: &str| {
            std::fs::write(&path, text).unwrap();
            let keeper = Keeper::new(home.path().to_path_buf());
            SavedEvening::summary_of(&keeper.load(FILE)).unwrap().state
        };
        let least = r#"{"version": 1, "saved_at": 5, "party": {}}"#;
        assert_eq!(state(least), SummaryState::Songs(0));
        assert_eq!(state(r#"{"version": 9}"#), SummaryState::Newer);
        assert_eq!(state("nonsense"), SummaryState::Broken);
        let twice = r#"{"version": 1, "saved_at": 5, "party": {"guests": [
            {"id": "a", "name": "Ada", "phone": true}, {"id": "a", "name": "Bob", "phone": true}]}}"#;
        assert_eq!(state(twice), SummaryState::Broken);
    }

    #[test]
    fn only_songs_and_wishes_make_an_evening() {
        assert!(!evening().is_empty());
        let mut nothing = SavedEvening::default();
        nothing.party.guests = evening().party.guests;
        assert!(nothing.is_empty(), "they are asked for their names anyway");
        nothing.party.wishes = evening().party.wishes;
        assert!(!nothing.is_empty());
    }
}
