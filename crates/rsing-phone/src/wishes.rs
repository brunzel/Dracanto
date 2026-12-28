//! Who wants to sing what. People with the same wish are a group, and groups sing in the
//! order of their first wishes: whoever waited long for others does not lose the place.
//! Until they sing, others can join them.

use std::collections::BTreeMap;
use std::time::Instant;

use rsing_library::stats::Person;
use serde::{Deserialize, Serialize};

/// Nobody may fill the list alone.
pub const MAX_WISHES: usize = 5;
/// As many as may sing at once.
pub const MAX_SINGERS: usize = rsing_platform::mic::MAX_PLAYERS;

/// Somebody with a phone. The id is that of the phone, the name may change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guest {
    pub id: String,
    pub name: String,
    /// Since then this person waits for the song.
    since: Instant,
}

impl Guest {
    /// Somebody who begins to wait now.
    pub fn new(id: String, name: String) -> Self {
        let since = Instant::now();
        Guest { id, name, since }
    }
}

/// People who want to sing a song together. It begins with the wish of one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: u64,
    pub song: String,
    /// In the order in which they came.
    pub guests: Vec<Guest>,
    /// Who sings also without others.
    alone: Option<String>,
}

impl Group {
    fn has(&self, id: &str) -> bool {
        self.guests.iter().any(|guest| guest.id == id)
    }

    fn full(&self) -> bool {
        self.guests.len() >= MAX_SINGERS
    }

    /// Nobody is missing any more.
    fn ready(&self) -> bool {
        match self.guests.as_slice() {
            [guest] => self.alone.as_ref() == Some(&guest.id),
            guests => !guests.is_empty(),
        }
    }

    /// How long the first of them has waited.
    fn waits_ms(&self) -> u64 {
        let since = self.guests.iter().map(|guest| guest.since).min();
        since.map_or(0, |since| since.elapsed().as_millis() as u64)
    }

    pub fn names(&self) -> Vec<String> {
        self.guests.iter().map(|guest| guest.name.clone()).collect()
    }
}

/// What one phone sees of all this.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    /// A phone asks for the board again when this changes.
    pub revision: u64,
    /// The same for the list of songs.
    pub songs: u64,
    pub open: Vec<Shown>,
    pub queue: Vec<Shown>,
    /// Who is on the stage.
    pub now: Option<Shown>,
    /// The microphones of the computer, which a singer can take instead of the phone.
    pub microphones: Vec<Microphone>,
    /// The one that the singer took.
    pub microphone: Option<Microphone>,
    /// Everybody, for the organizer. Others get an empty list.
    pub singers: Vec<Singer>,
    /// The profiles that the organizer can give to them. Others get an empty list.
    #[serde(default)]
    pub profiles: Vec<Person>,
    pub organizer: bool,
    /// Wishes count: the game is in the mode for them.
    pub accepting: bool,
    /// The microphones of the group on the stage, until its song begins.
    pub check: Option<Vec<Check>>,
    /// How often songs were sung this evening. The others are not in here.
    #[serde(default)]
    pub sung: BTreeMap<String, u32>,
    /// The colors of the game, as a style sheet.
    pub theme: String,
}

/// Whether the microphone of a singer works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub ready: bool,
}

/// Somebody at the party.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Singer {
    pub id: String,
    pub name: String,
    /// Has a phone, and whether it is connected.
    pub phone: bool,
    pub here: bool,
    pub organizer: bool,
    pub microphone: Option<Microphone>,
    /// The results belong to it. Without one, the name counts.
    #[serde(default)]
    pub profile: Option<Person>,
}

/// Device and channel.
pub type Microphone = (String, i64);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub id: u64,
    pub song: String,
    pub names: Vec<String>,
    /// The phone that asks takes part.
    pub mine: bool,
    /// How long they have waited when this was told.
    #[serde(default)]
    pub waits_ms: u64,
}

#[derive(Default)]
pub struct Wishes {
    /// Everybody who waits, in the order of the first wishes.
    groups: Vec<Group>,
    now: Option<Group>,
    /// Song and how often it was sung to its end.
    sung: BTreeMap<String, u32>,
    revision: u64,
    created: u64,
}

impl Wishes {
    /// A group is on the stage.
    pub fn on_stage(&self) -> bool {
        self.now.is_some()
    }

    /// `guest` wants to sing `song`, with whoever has waited longest for it. Returns
    /// whether the wish counts.
    pub fn wish(&mut self, song: &str, guest: Guest) -> bool {
        let mut same = self.groups.iter().filter(|group| group.song == song);
        if same.any(|group| group.has(&guest.id)) {
            return false;
        }
        let mut groups = self.groups.iter_mut();
        if let Some(group) = groups.find(|group| group.song == song && !group.full()) {
            group.guests.push(guest);
        } else {
            let own = |group: &&Group| group.guests.len() == 1 && group.has(&guest.id);
            if self.groups.iter().filter(own).count() >= MAX_WISHES {
                return false;
            }
            self.create(song).guests.push(guest);
        }
        self.revision += 1;
        true
    }

    fn create(&mut self, song: &str) -> &mut Group {
        self.created += 1;
        self.groups.push(Group {
            id: self.created,
            song: song.to_string(),
            guests: Vec::new(),
            alone: None,
        });
        self.groups.last_mut().expect("just pushed")
    }

    /// Whoever waits alone for others sings also without them, or rather not.
    pub fn alone(&mut self, song: &str, id: &str, alone: bool) {
        let mut groups = self.groups.iter_mut();
        let own = groups.find(|g| g.song == song && g.guests.len() == 1 && g.has(id));
        if let Some(group) = own {
            group.alone = alone.then(|| id.to_string());
            self.revision += 1;
        }
    }

    /// The organizer lets `guests` sing `song`, also a single one. If one of them wants to
    /// sing it already, the others join.
    pub fn assign(&mut self, song: &str, guests: Vec<Guest>) {
        if guests.is_empty() {
            return;
        }
        let wanted =
            |group: &&Group| group.song == song && guests.iter().any(|guest| group.has(&guest.id));
        let group = self.groups.iter().find(wanted).map(|group| group.id);
        let group = group.unwrap_or_else(|| self.create(song).id);
        self.join(group, guests);
        if let Some(group) = self.groups.iter_mut().find(|other| other.id == group) {
            if let [only] = group.guests.as_slice() {
                group.alone = Some(only.id.clone());
            }
        }
    }

    /// The organizer lets `guests` sing with a group, or with somebody who waits.
    pub fn join(&mut self, group: u64, guests: Vec<Guest>) {
        let Some(at) = self.groups.iter().position(|other| other.id == group) else {
            return;
        };
        let song = self.groups[at].song.clone();
        for guest in guests {
            let known = |g: &Group| g.song == song && g.has(&guest.id);
            // Whoever sings it with others stays with them.
            if self.groups[at].full()
                || self.groups[at].has(&guest.id)
                || self.groups.iter().any(|g| known(g) && g.guests.len() > 1)
            {
                continue;
            }
            // An own wish for this song is fulfilled.
            for other in self.groups.iter_mut().filter(|other| known(other)) {
                other.guests.clear();
            }
            self.groups[at].guests.push(guest);
        }
        self.groups.retain(|group| !group.guests.is_empty());
        self.revision += 1;
    }

    /// The organizer takes a group or a wish off the list.
    pub fn dissolve(&mut self, id: u64) {
        let before = self.groups.len();
        self.groups.retain(|group| group.id != id);
        self.revision += u64::from(before != self.groups.len());
    }

    /// A group sings before all others.
    pub fn prefer(&mut self, id: u64) {
        if let Some(at) = self.groups.iter().position(|group| group.id == id) {
            self.groups[..=at].rotate_right(1);
            self.revision += 1;
        }
    }

    /// Take a wish back. Who remains alone waits again, at the same place.
    pub fn withdraw(&mut self, song: &str, id: &str) {
        self.remove(id, |wanted| wanted == song);
    }

    /// Somebody is gone.
    pub fn forget(&mut self, id: &str) {
        self.remove(id, |_| true);
    }

    fn remove(&mut self, id: &str, concerns: impl Fn(&str) -> bool) {
        let mut left = Vec::new();
        for group in &mut self.groups {
            if group.has(id) && concerns(&group.song) {
                group.guests.retain(|guest| guest.id != id);
                left.push(group.id);
            }
        }
        for id in &left {
            self.merge(*id);
        }
        self.groups.retain(|group| !group.guests.is_empty());
        self.revision += u64::from(!left.is_empty());
    }

    /// Who remains alone sings with others who want the same song by now, and a free place
    /// in a group is for whoever waits alone for it.
    fn merge(&mut self, id: u64) {
        let Some(at) = self.groups.iter().position(|group| group.id == id) else {
            return;
        };
        let free = |group: &Group| !group.guests.is_empty() && !group.full();
        let waits = |group: &Group| !group.guests.is_empty() && !group.ready();
        let own = &self.groups[at];
        let others = |(other, group): &(usize, &Group)| {
            let same = *other != at && group.song == own.song;
            same && free(own) && free(group) && (waits(own) || waits(group))
        };
        let other = self.groups.iter().enumerate().find(others);
        if let Some((other, _)) = other {
            // The earlier wish keeps its place.
            let (to, from) = (at.min(other), at.max(other));
            let later = std::mem::take(&mut self.groups[from].guests);
            self.groups[to].guests.extend(later);
        }
    }

    /// Whether `id` waits for a song or sings.
    pub fn concern(&self, id: &str) -> bool {
        self.groups
            .iter()
            .chain(&self.now)
            .any(|group| group.has(id))
    }

    /// Drop everything that `keeps` refuses: songs that are gone.
    pub fn keep_songs(&mut self, keeps: impl Fn(&str) -> bool) {
        self.groups.retain(|group| keeps(&group.song));
        self.revision += 1;
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        let groups = self.groups.iter_mut().chain(self.now.as_mut());
        let guests = groups.flat_map(|group| group.guests.iter_mut());
        for guest in guests.filter(|guest| guest.id == id && guest.name != name) {
            guest.name = name.to_string();
            self.revision += 1;
        }
    }

    /// Who can go on the stage, in this order.
    pub fn queue(&self) -> impl Iterator<Item = &Group> {
        self.groups.iter().filter(|group| group.ready())
    }

    /// Who still looks for others.
    pub fn open(&self) -> impl Iterator<Item = &Group> {
        self.groups.iter().filter(|group| !group.ready())
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The first group goes on the stage.
    pub fn take_first(&mut self) -> Option<Group> {
        let first = self.groups.iter().position(Group::ready)?;
        self.revision += 1;
        let group = self.groups.remove(first);
        self.now = Some(group.clone());
        Some(group)
    }

    /// The group on the stage does not sing now, but as soon as possible.
    pub fn take_back(&mut self) {
        if let Some(group) = self.now.take() {
            self.groups.insert(0, group);
            self.revision += 1;
        }
    }

    /// The group on the stage has sung to the end. In a medley, every song counts.
    pub fn count(&mut self) {
        if let Some(group) = &self.now {
            for song in crate::songs::parts(&group.song) {
                *self.sung.entry(song.to_string()).or_default() += 1;
            }
            self.revision += 1;
        }
    }

    /// A new evening: nothing was sung yet. The wishes stay.
    pub fn start_over(&mut self) {
        self.sung.clear();
        self.revision += 1;
    }

    /// The song of the group is over.
    pub fn leave_stage(&mut self) {
        if self.now.take().is_some() {
            self.revision += 1;
        }
    }

    /// Everything about wishes for the phone `id`.
    pub fn board(&self, id: &str, songs: u64) -> Board {
        let group = |group: &Group| Shown {
            id: group.id,
            song: group.song.clone(),
            names: group.names(),
            mine: group.has(id),
            waits_ms: group.waits_ms(),
        };
        Board {
            revision: self.revision,
            songs,
            open: self.open().map(group).collect(),
            queue: self.queue().map(group).collect(),
            now: self.now.as_ref().map(group),
            sung: self.sung.clone(),
            ..Board::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guest(name: &str) -> Guest {
        Guest::new(name.to_lowercase(), name.into())
    }

    fn queue(wishes: &Wishes) -> Vec<String> {
        let show = |p: &Group| format!("{}: {}", p.song, p.names().join(" & "));
        wishes.queue().map(show).collect()
    }

    fn open(wishes: &Wishes) -> Vec<String> {
        let show = |g: &Group| format!("{}: {}", g.song, g.names().join(" & "));
        wishes.open().map(show).collect()
    }

    #[test]
    fn the_same_wish_makes_a_pair() {
        let mut wishes = Wishes::default();
        assert!(wishes.wish("x", guest("Ada")));
        assert!(!wishes.wish("x", guest("Ada")), "not with oneself");
        assert!(wishes.wish("y", guest("Bob")));
        assert!(wishes.wish("x", guest("Cleo")));
        assert_eq!(queue(&wishes), ["x: Ada & Cleo"]);
        assert_eq!(open(&wishes), ["y: Bob"]);
        assert!(!wishes.wish("x", guest("Ada")), "sings it already");
    }

    #[test]
    fn others_join_a_group_until_six_sing() {
        let mut wishes = Wishes::default();
        for name in ["A", "B", "C", "D", "E", "F", "G"] {
            assert!(wishes.wish("x", guest(name)));
        }
        assert_eq!(queue(&wishes), ["x: A & B & C & D & E & F"]);
        assert_eq!(open(&wishes), ["x: G"]);
        wishes.withdraw("x", "b");
        assert_eq!(
            queue(&wishes),
            ["x: A & C & D & E & F & G"],
            "G has waited for this place"
        );
        wishes.withdraw("x", "c");
        assert_eq!(queue(&wishes), ["x: A & D & E & F & G"], "they stay");
        wishes.wish("x", guest("H"));
        wishes.wish("x", guest("I"));
        assert_eq!(queue(&wishes), ["x: A & D & E & F & G & H"]);
        assert_eq!(open(&wishes), ["x: I"]);
    }

    #[test]
    fn the_first_wish_decides_the_order_and_not_the_match() {
        let mut wishes = Wishes::default();
        for (song, name) in [("x", "Ada"), ("y", "Bob"), ("z", "Cleo")] {
            wishes.wish(song, guest(name));
        }
        wishes.wish("z", guest("Dora"));
        wishes.wish("y", guest("Dora"));
        assert_eq!(queue(&wishes), ["y: Bob & Dora", "z: Cleo & Dora"]);
        wishes.wish("x", guest("Emil"));
        assert_eq!(queue(&wishes)[0], "x: Ada & Emil", "she waited longest");
    }

    #[test]
    fn a_group_has_waited_as_long_as_its_first_guest() {
        let mut wishes = Wishes::default();
        let ago = |seconds| Instant::now() - std::time::Duration::from_secs(seconds);
        let (mut ada, mut bob) = (guest("Ada"), guest("Bob"));
        (ada.since, bob.since) = (ago(600), ago(60));
        wishes.wish("x", ada);
        wishes.wish("x", bob);
        let minutes = |wishes: &Wishes, list: fn(Board) -> Vec<Shown>| {
            list(wishes.board("", 0))[0].waits_ms / 60_000
        };
        assert_eq!(minutes(&wishes, |board| board.queue), 10);
        wishes.withdraw("x", "ada");
        assert_eq!(minutes(&wishes, |board| board.open), 1, "Bob came later");
    }

    #[test]
    fn who_remains_alone_keeps_the_place() {
        let mut wishes = Wishes::default();
        for (song, name) in [("y", "Cleo"), ("x", "Ada"), ("x", "Bob"), ("z", "Dora")] {
            wishes.wish(song, guest(name));
        }
        wishes.withdraw("y", "ada");
        assert_eq!(queue(&wishes).len(), 1, "another song");
        wishes.withdraw("x", "ada");
        assert!(queue(&wishes).is_empty());
        assert_eq!(open(&wishes), ["y: Cleo", "x: Bob", "z: Dora"]);
        wishes.wish("x", guest("Ada"));
        wishes.forget("bob");
        assert_eq!(open(&wishes), ["y: Cleo", "x: Ada", "z: Dora"]);
    }

    #[test]
    fn who_remains_alone_joins_others_with_the_same_wish() {
        let mut wishes = Wishes::default();
        for name in ["A", "B", "C", "D", "E", "F", "G", "H"] {
            wishes.wish("x", guest(name));
        }
        assert_eq!(queue(&wishes)[1], "x: G & H");
        for id in ["b", "c", "d", "e", "f"] {
            wishes.withdraw("x", id);
        }
        assert_eq!(queue(&wishes), ["x: A & G & H"]);
    }

    #[test]
    fn who_says_so_sings_alone_at_the_place_of_the_wish() {
        let mut wishes = Wishes::default();
        for (song, name) in [("x", "Ada"), ("y", "Bob"), ("y", "Cleo")] {
            wishes.wish(song, guest(name));
        }
        wishes.alone("y", "bob", true);
        wishes.alone("x", "bob", true);
        assert_eq!(
            queue(&wishes),
            ["y: Bob & Cleo"],
            "nobody decides for others"
        );
        wishes.alone("x", "ada", true);
        assert_eq!(queue(&wishes)[0], "x: Ada");
        wishes.alone("x", "ada", false);
        assert_eq!(open(&wishes), ["x: Ada"]);
        // Others can still come, but whoever remains then did not say it.
        wishes.alone("x", "ada", true);
        wishes.wish("x", guest("Dora"));
        assert_eq!(queue(&wishes)[0], "x: Ada & Dora");
        wishes.withdraw("x", "ada");
        assert_eq!(open(&wishes), ["x: Dora"]);
        wishes.wish("x", guest("Ada"));
        wishes.withdraw("x", "dora");
        assert_eq!(queue(&wishes)[0], "x: Ada", "she did");
    }

    #[test]
    fn the_organizer_adds_singers_to_a_wish_and_to_a_group() {
        let mut wishes = Wishes::default();
        for (song, name) in [("x", "Ada"), ("y", "Bob"), ("y", "Cleo"), ("x", "Emil")] {
            wishes.wish(song, guest(name));
        }
        wishes.wish("z", guest("Fay"));
        let id = |wishes: &Wishes, song: &str| {
            let mut groups = wishes.queue().chain(wishes.open());
            groups.find(|group| group.song == song).unwrap().id
        };
        let waits = id(&wishes, "z");
        wishes.join(waits, vec![guest("Opa"), guest("Fay")]);
        assert_eq!(queue(&wishes)[2], "z: Fay & Opa");
        let group = id(&wishes, "y");
        let many = ["Opa", "Bob", "1", "2", "3", "4", "5"];
        wishes.join(group, many.map(guest).to_vec());
        assert_eq!(queue(&wishes)[1], "y: Bob & Cleo & Opa & 1 & 2 & 3");
        // The own wish of somebody who joins is fulfilled.
        wishes.wish("y", guest("Gil"));
        wishes.withdraw("y", "1");
        let gil = guest("Gil");
        wishes.join(group, vec![gil]);
        assert_eq!(queue(&wishes)[1], "y: Bob & Cleo & Opa & 2 & 3 & Gil");
        assert!(open(&wishes).is_empty());
        wishes.join(99, vec![guest("Hal")]);
        assert_eq!(queue(&wishes).len(), 3);
    }

    #[test]
    fn songs_count_when_they_were_sung_to_the_end() {
        let mut wishes = Wishes::default();
        let sung = |wishes: &Wishes| {
            let sung = wishes.board("", 0).sung.into_iter();
            sung.map(|(song, times)| format!("{song}{times}"))
                .collect::<Vec<_>>()
        };
        for song in ["x", "x+y", "z"] {
            wishes.assign(song, vec![guest("Ada")]);
            wishes.take_first();
            if song != "z" {
                let revision = wishes.revision();
                wishes.count();
                assert_ne!(wishes.revision(), revision, "the phones ask again");
            }
            wishes.leave_stage();
        }
        wishes.count();
        assert_eq!(sung(&wishes), ["x2", "y1"], "z was not finished");
        wishes.start_over();
        assert!(sung(&wishes).is_empty());
    }

    #[test]
    fn a_pair_goes_on_the_stage_and_leaves_it() {
        let mut wishes = Wishes::default();
        for (song, name) in [("x", "A"), ("x", "B"), ("y", "C"), ("y", "D")] {
            wishes.wish(song, guest(name));
        }
        let last = wishes.queue().last().unwrap().id;
        wishes.prefer(last);
        assert_eq!(queue(&wishes), ["y: C & D", "x: A & B"]);
        assert_eq!(wishes.take_first().unwrap().song, "y");
        wishes.rename("c", "Cleo");
        let board = wishes.board("c", 0);
        assert_eq!(board.now.unwrap().names, ["Cleo", "D"]);
        assert!(!board.queue[0].mine);
        wishes.take_back();
        assert_eq!(queue(&wishes)[0], "y: Cleo & D");
        wishes.take_first();
        let revision = wishes.revision();
        wishes.leave_stage();
        assert!(wishes.board("c", 0).now.is_none());
        assert_ne!(wishes.revision(), revision);
        wishes.keep_songs(|song| song != "x");
        assert!(wishes.take_first().is_none());
    }

    #[test]
    fn the_organizer_assigns_songs_and_orders_the_groups() {
        let mut wishes = Wishes::default();
        wishes.wish("x", guest("Ada"));
        wishes.wish("y", guest("Ada"));
        wishes.assign("x", vec![guest("Ada")]);
        wishes.assign("z", vec![guest("Bob"), guest("Cleo")]);
        wishes.assign("z", Vec::new());
        assert_eq!(queue(&wishes), ["x: Ada", "z: Bob & Cleo"]);
        assert_eq!(open(&wishes), ["y: Ada"]);
        // Others join whoever sings alone.
        wishes.wish("x", guest("Dora"));
        assert_eq!(queue(&wishes)[0], "x: Ada & Dora");
        let last = wishes.queue().nth(1).unwrap().id;
        wishes.prefer(last);
        assert_eq!(queue(&wishes)[0], "z: Bob & Cleo");
        wishes.dissolve(last);
        wishes.dissolve(99);
        assert_eq!(queue(&wishes), ["x: Ada & Dora"]);
    }

    #[test]
    fn nobody_fills_the_list_but_everybody_may_join() {
        let mut wishes = Wishes::default();
        for song in 0..9 {
            wishes.wish(&song.to_string(), guest("Ada"));
        }
        assert_eq!(open(&wishes).len(), MAX_WISHES);
        wishes.alone("0", "ada", true);
        assert!(!wishes.wish("7", guest("Ada")), "nor alone");
        wishes.wish("8", guest("Bob"));
        assert!(wishes.wish("8", guest("Ada")));
        assert_eq!(queue(&wishes), ["0: Ada", "8: Bob & Ada"]);
    }
}
