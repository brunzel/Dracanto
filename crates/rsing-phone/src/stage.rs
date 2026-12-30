//! Who sings now and who comes next, for the phones of these people. Every mode can tell it,
//! see [`crate::room::Room::announce`].

use serde::{Deserialize, Serialize};

use crate::wishes::Microphone;

/// The round on the stage and the one after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage {
    /// The name of the mode, as the screen shows it.
    pub mode: String,
    pub now: Option<Act>,
    pub next: Option<Act>,
}

/// A song and its singers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Act {
    /// The names of [`crate::room::Room::set_people`].
    pub names: Vec<String>,
    /// Empty while nobody knows it.
    pub song: String,
    /// Seconds until it begins by itself.
    pub begins_in: Option<f64>,
}

/// What one of the singers reads on the phone.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Turn {
    pub mode: String,
    /// On the stage already; otherwise the next one.
    pub now: bool,
    /// The place among the singers, for the color.
    pub at: usize,
    pub song: String,
    /// Who sings it as well.
    pub with: Vec<String>,
    pub begins_in: Option<f64>,
}

impl Stage {
    /// What concerns `person`: the song on the stage before the next one.
    pub fn turn(&self, person: &str) -> Option<Turn> {
        let acts = [(true, &self.now), (false, &self.next)];
        let (now, act, at) = acts.into_iter().find_map(|(now, act)| {
            let act = act.as_ref()?;
            let at = act.names.iter().position(|name| name == person)?;
            Some((now, act, at))
        })?;
        let others = act.names.iter().filter(|name| *name != person);
        Some(Turn {
            mode: self.mode.clone(),
            now,
            at,
            song: act.song.clone(),
            with: others.cloned().collect(),
            begins_in: act.begins_in,
        })
    }
}

/// What somebody has to sing into, as far as the phones tell it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Voice {
    /// Nothing: the microphone of the place counts, if there is one.
    NoPhone,
    /// This one of the computer, chosen instead of a phone.
    Wired(Microphone),
    /// A phone that listens.
    On,
    /// The phone is connected, but nobody has turned its microphone on.
    Off,
    /// The phone was here and is gone, for example because it is locked.
    Away,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_is_on_the_stage_reads_that_before_the_next_song() {
        let act = |names: &[&str], song: &str, begins_in| Act {
            names: names.iter().map(|name| name.to_string()).collect(),
            song: song.into(),
            begins_in,
        };
        let stage = Stage {
            mode: "League".into(),
            now: Some(act(&["Ada", "Bob"], "One", None)),
            next: Some(act(&["Bob", "Cleo"], "", Some(12.0))),
        };
        let told = |name: &str| {
            let turn = stage.turn(name)?;
            assert_eq!(turn.mode, "League");
            assert_eq!(turn.at, usize::from(name == "Bob" || name == "Cleo"));
            Some((turn.now, turn.song, turn.with.join(" & "), turn.begins_in))
        };
        assert_eq!(told("Ada"), Some((true, "One".into(), "Bob".into(), None)));
        assert_eq!(told("Bob"), Some((true, "One".into(), "Ada".into(), None)));
        let next = Some((false, String::new(), "Bob".into(), Some(12.0)));
        assert_eq!(told("Cleo"), next);
        assert_eq!(told("Dora"), None);
    }
}
