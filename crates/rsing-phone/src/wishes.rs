//! Who wants to sing what. People with the same wish are a group, and until they sing,
//! others can join them. Whoever has not sung for longest sings next, see [`Wishes::queue`].

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use rsing_library::saved_contests::SavedSong;
use rsing_library::saved_evening::{SavedParty, SavedSinger, SavedWish};
use rsing_library::stats::Person;
use serde::{Deserialize, Serialize};

use crate::songs::Songs;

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
    /// And so long before the last start of the game.
    before_ms: u64,
}

impl Guest {
    /// Somebody who begins to wait now.
    pub fn new(id: String, name: String) -> Self {
        let since = Instant::now();
        Guest {
            id,
            name,
            since,
            before_ms: 0,
        }
    }

    fn waited_ms(&self) -> u64 {
        self.before_ms + self.since.elapsed().as_millis() as u64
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
    /// Groups with a mark sing before all others, and the highest one first.
    mark: u64,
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
        let waited = self.guests.iter().map(Guest::waited_ms);
        waited.max().unwrap_or(0)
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
    /// The songs begin by themselves.
    #[serde(default)]
    pub automatic: bool,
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
    /// Who of them can go on the stage, as places in `groups` in the order of the queue.
    order: Vec<usize>,
    now: Option<Group>,
    /// It has sung to the end.
    done: bool,
    /// Song and how often it was sung to its end.
    sung: BTreeMap<String, u32>,
    /// How many groups have sung to the end, and at which of them everybody sang last.
    turn: u64,
    turns: HashMap<String, u64>,
    /// The highest mark that a group got.
    marks: u64,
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
        self.changed();
        true
    }

    /// The phones ask again. The order is worked out here, once for all of them.
    fn changed(&mut self) {
        self.revision += 1;
        self.order = self.work_out_order();
    }

    /// Song by song, as if everybody sang to the end, also the group on the stage.
    fn work_out_order(&self) -> Vec<usize> {
        // Everybody gets a number, so that the ids are looked up only once.
        let mut numbers = HashMap::new();
        // Nothing for whoever has not sung yet, and that comes first.
        let mut last: Vec<Option<u64>> = Vec::new();
        let mut number = |guest: &Guest| {
            *numbers.entry(guest.id.clone()).or_insert_with(|| {
                last.push(self.turns.get(&guest.id).copied());
                last.len() - 1
            })
        };
        let mut numbered = |group: &Group| -> Vec<usize> {
            let guests = group.guests.iter();
            guests.map(&mut number).collect()
        };
        let on_stage = self.now.as_ref().map(&mut numbered).unwrap_or_default();
        let singers: Vec<_> = self.groups.iter().map(numbered).collect();
        let ready = |&at: &usize| self.groups[at].ready();
        let mut waiting: Vec<_> = (0..self.groups.len()).filter(ready).collect();
        let mut order = Vec::with_capacity(waiting.len());
        let (mut turn, mut sings) = (self.turn, &on_stage);
        loop {
            if !sings.is_empty() {
                turn += 1;
                sings.iter().for_each(|&singer| last[singer] = Some(turn));
            }
            let rank = |&(_, &at): &(usize, &usize)| {
                let again = singers[at].iter().any(|&singer| last[singer] == Some(turn));
                let mark = Reverse(self.groups[at].mark);
                (mark, again, last[singers[at][0]], at)
            };
            let Some((next, _)) = waiting.iter().enumerate().min_by_key(rank) else {
                return order;
            };
            let at = waiting.remove(next);
            sings = &singers[at];
            order.push(at);
        }
    }

    fn create(&mut self, song: &str) -> &mut Group {
        self.created += 1;
        self.groups.push(Group {
            id: self.created,
            song: song.to_string(),
            guests: Vec::new(),
            alone: None,
            mark: 0,
        });
        self.groups.last_mut().expect("just pushed")
    }

    /// Whoever waits alone for others sings also without them, or rather not.
    pub fn alone(&mut self, song: &str, id: &str, alone: bool) {
        let mut groups = self.groups.iter_mut();
        let own = groups.find(|g| g.song == song && g.guests.len() == 1 && g.has(id));
        if let Some(group) = own {
            group.alone = alone.then(|| id.to_string());
            self.changed();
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
                self.changed();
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
        self.changed();
    }

    /// The organizer takes a group or a wish off the list.
    pub fn dissolve(&mut self, id: u64) {
        let before = self.groups.len();
        self.groups.retain(|group| group.id != id);
        if before != self.groups.len() {
            self.changed();
        }
    }

    /// A group sings before all others, whoever is in it.
    pub fn prefer(&mut self, id: u64) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            self.marks += 1;
            group.mark = self.marks;
            self.changed();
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
        if !left.is_empty() {
            self.changed();
        }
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
            // The earlier wish counts, and whoever was put first stays there.
            let (to, from) = (at.min(other), at.max(other));
            let later = std::mem::take(&mut self.groups[from].guests);
            let mark = self.groups[from].mark;
            let group = &mut self.groups[to];
            group.guests.extend(later);
            group.mark = group.mark.max(mark);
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
        self.changed();
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        let groups = self.groups.iter_mut().chain(self.now.as_mut());
        let guests = groups.flat_map(|group| group.guests.iter_mut());
        for guest in guests.filter(|guest| guest.id == id && guest.name != name) {
            guest.name = name.to_string();
            self.revision += 1;
        }
    }

    /// Who can go on the stage, in this order:
    ///
    /// 1. whoever was put first, or came back from the stage
    /// 2. groups without anybody from the song before
    /// 3. the group whose first guest has not sung for longest, or not at all
    /// 4. the older first wish.
    ///
    /// Only the first guest counts for the place, so nobody loses it by singing along with
    /// others, and nobody gets ahead with somebody new. But then everybody has sung.
    pub fn queue(&self) -> impl Iterator<Item = &Group> {
        self.order.iter().map(|&at| &self.groups[at])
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
        let first = *self.order.first()?;
        let group = self.groups.remove(first);
        self.enter_stage(group.clone());
        Some(group)
    }

    fn enter_stage(&mut self, group: Group) {
        self.now = Some(group);
        self.done = false;
        self.changed();
    }

    /// The group on the stage sings behind the next one, which takes its place. Without a
    /// next one, everything stays.
    pub fn later(&mut self) -> Option<Group> {
        let next = self.queue().next()?.id;
        self.take_back();
        let at = self.groups.iter().position(|group| group.id == next)?;
        let group = self.groups.remove(at);
        self.enter_stage(group.clone());
        Some(group)
    }

    /// The group on the stage does not sing now, but as soon as possible.
    pub fn take_back(&mut self) {
        if let Some(mut group) = self.now.take() {
            self.marks += 1;
            group.mark = self.marks;
            let at = self.groups.partition_point(|other| other.id < group.id);
            self.groups.insert(at, group);
            self.changed();
        }
    }

    /// The group on the stage has sung to the end. In a medley, every song counts, but it
    /// is one turn for its singers.
    pub fn count(&mut self) {
        if let Some(group) = &self.now {
            self.done = true;
            for song in crate::songs::parts(&group.song) {
                *self.sung.entry(song.to_string()).or_default() += 1;
            }
            self.turn += 1;
            let ids = group.guests.iter().map(|guest| guest.id.clone());
            self.turns.extend(ids.map(|id| (id, self.turn)));
            self.changed();
        }
    }

    /// A new evening: nobody has sung yet. The wishes stay.
    pub fn start_over(&mut self) {
        self.sung.clear();
        self.turns.clear();
        self.turn = 0;
        self.changed();
    }

    /// The song of the group is over.
    pub fn leave_stage(&mut self) {
        if self.now.take().is_some() {
            self.changed();
        }
    }

    /// A phone has a new id, and everything that belonged to the old one is its own.
    pub fn change_id(&mut self, old: &str, new: &str) {
        for group in self.groups.iter_mut().chain(self.now.as_mut()) {
            for guest in group.guests.iter_mut().filter(|guest| guest.id == old) {
                guest.id = new.to_string();
            }
            if group.alone.as_deref() == Some(old) {
                group.alone = Some(new.to_string());
            }
        }
        if let Some(turn) = self.turns.remove(old) {
            self.turns.insert(new.to_string(), turn);
        }
        self.changed();
    }

    /// Write everything into `party` that goes on after a restart. A group on the stage that
    /// has not sung to the end sings first then.
    pub fn save(&self, songs: &Songs, party: &mut SavedParty) {
        let stage = self.now.as_ref().filter(|_| !self.done);
        let mut groups: Vec<_> = self.groups.iter().chain(stage).collect();
        groups.sort_by_key(|group| group.id);
        let singer = |guest: &Guest| SavedSinger {
            guest: guest.id.clone(),
            waited_ms: guest.waited_ms(),
        };
        let wish = |group: &Group| SavedWish {
            songs: songs.saved(&group.song),
            singers: group.guests.iter().map(singer).collect(),
            alone: group.alone.clone(),
            first: match stage.is_some_and(|now| now.id == group.id) {
                true => self.marks + 1,
                false => group.mark,
            },
        };
        party.wishes = groups.into_iter().map(wish).collect();
        let sung = self.sung.iter();
        let sung = sung.filter_map(|(song, times)| Some((songs.saved(song).pop()?, *times)));
        party.sung = sung.collect();
        party.turn = self.turn;
        party.turns = self.turns.clone().into_iter().collect();
    }

    /// Go on with what [`Wishes::save`] has written. `guests` tells who everybody of the file
    /// is now, and `song` finds a song or a medley, unless it is gone.
    pub fn resume(
        &mut self,
        party: &SavedParty,
        guests: &HashMap<String, Guest>,
        song: impl Fn(&[SavedSong]) -> Option<String>,
    ) {
        *self = Wishes {
            // The phones know the old number.
            revision: self.revision,
            turn: party.turn,
            ..Wishes::default()
        };
        for (sung, times) in &party.sung {
            if let Some(sung) = song(std::slice::from_ref(sung)) {
                self.sung.insert(sung, *times);
            }
        }
        for (id, turn) in &party.turns {
            let id = guests.get(id).map_or(id, |guest| &guest.id);
            self.turns.insert(id.clone(), *turn);
        }
        for wish in &party.wishes {
            let Some(song) = song(&wish.songs) else {
                continue;
            };
            let mut singers: Vec<Guest> = Vec::new();
            for singer in &wish.singers {
                let Some(guest) = guests.get(&singer.guest) else {
                    continue;
                };
                // Two charts may have become one.
                let known = |group: &Group| group.song == song && group.has(&guest.id);
                let twice = singers.iter().any(|singer| singer.id == guest.id);
                if singers.len() < MAX_SINGERS && !twice && !self.groups.iter().any(known) {
                    singers.push(Guest {
                        before_ms: singer.waited_ms,
                        ..guest.clone()
                    });
                }
            }
            if singers.is_empty() {
                continue;
            }
            let group = self.create(&song);
            group.guests = singers;
            let alone = wish.alone.as_ref().and_then(|id| guests.get(id));
            group.alone = alone.map(|guest| guest.id.clone());
            group.mark = wish.first;
            self.marks = self.marks.max(wish.first);
        }
        self.changed();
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

    /// Somebody who also sings alone.
    fn solo(wishes: &mut Wishes, name: &str, songs: &[&str]) {
        for song in songs {
            assert!(wishes.wish(song, guest(name)));
            wishes.alone(song, &name.to_lowercase(), true);
        }
    }

    /// The next group sings to the end.
    fn sing(wishes: &mut Wishes) -> String {
        let group = wishes.take_first().expect("somebody waits");
        wishes.count();
        wishes.leave_stage();
        format!("{}: {}", group.song, group.names().join(" & "))
    }

    /// The songs in the order of the queue.
    fn songs(wishes: &Wishes) -> String {
        wishes.queue().map(|group| group.song.as_str()).collect()
    }

    #[test]
    fn who_is_quick_with_five_wishes_does_not_sing_five_times_in_a_row() {
        let mut wishes = Wishes::default();
        solo(&mut wishes, "Ada", &["1", "2", "3", "4", "5"]);
        solo(&mut wishes, "Bob", &["b", "c"]);
        let told = queue(&wishes);
        assert_eq!(songs(&wishes), "1b2c345");
        let sung: Vec<_> = told.iter().map(|_| sing(&mut wishes)).collect();
        assert_eq!(sung, told, "it goes on as the queue said");
    }

    #[test]
    fn nobody_sings_twice_in_a_row_while_others_wait() {
        let mut wishes = Wishes::default();
        // Rounds of wishes would let Ada sing twice in a row here.
        solo(&mut wishes, "Bob", &["b"]);
        solo(&mut wishes, "Ada", &["1", "2"]);
        solo(&mut wishes, "Bob", &["c"]);
        assert_eq!(songs(&wishes), "b1c2");
        // Cleo sang longer ago than Dora, but Ada would sing with her again.
        let mut wishes = Wishes::default();
        for (name, song) in [("Cleo", "x"), ("Dora", "y"), ("Ada", "z")] {
            solo(&mut wishes, name, &[song]);
            sing(&mut wishes);
        }
        wishes.wish("v", guest("Cleo"));
        wishes.wish("v", guest("Ada"));
        solo(&mut wishes, "Dora", &["w"]);
        assert_eq!(songs(&wishes), "wv");
        // Nobody waits for an empty stage.
        solo(&mut wishes, "Dora", &["u"]);
        wishes.withdraw("v", "cleo");
        wishes.withdraw("v", "ada");
        assert_eq!(songs(&wishes), "wu");
    }

    #[test]
    fn somebody_new_sings_before_those_who_have_sung() {
        let mut wishes = Wishes::default();
        solo(&mut wishes, "Ada", &["1", "2", "3"]);
        solo(&mut wishes, "Bob", &["b", "c"]);
        sing(&mut wishes);
        solo(&mut wishes, "Cleo", &["x", "y"]);
        assert_eq!(songs(&wishes), "bx2cy3", "once, and then in turn");
        assert_eq!(sing(&mut wishes), "b: Bob");
        assert_eq!(songs(&wishes), "x2cy3");
    }

    #[test]
    fn who_sings_along_has_sung_but_the_place_is_that_of_the_first_guest() {
        let mut wishes = Wishes::default();
        wishes.wish("x", guest("Ada"));
        wishes.wish("x", guest("Bob"));
        solo(&mut wishes, "Bob", &["b"]);
        solo(&mut wishes, "Cleo", &["c"]);
        assert_eq!(songs(&wishes), "xcb", "Bob sang with Ada");
        sing(&mut wishes);
        solo(&mut wishes, "Ada", &["a"]);
        assert_eq!(
            songs(&wishes),
            "cba",
            "the older wish of two who sang together"
        );
        // With somebody new, the group stays where it is.
        wishes.wish("a", guest("Dora"));
        assert_eq!(songs(&wishes), "cba");
        solo(&mut wishes, "Dora", &["d"]);
        assert_eq!(songs(&wishes), "cdba", "but she has a turn of her own");
    }

    #[test]
    fn who_was_put_first_or_came_back_sings_first() {
        let mut wishes = Wishes::default();
        solo(&mut wishes, "Ada", &["1", "2"]);
        solo(&mut wishes, "Bob", &["b", "c"]);
        sing(&mut wishes);
        let id = |wishes: &Wishes, song: &str| {
            let mut groups = wishes.queue();
            groups.find(|group| group.song == song).unwrap().id
        };
        let last = id(&wishes, "2");
        wishes.prefer(last);
        assert_eq!(songs(&wishes), "2bc", "although she has just sung");
        solo(&mut wishes, "Cleo", &["x"]);
        assert_eq!(songs(&wishes), "2bxc", "also when somebody new comes");
        let other = id(&wishes, "c");
        wishes.prefer(other);
        assert_eq!(songs(&wishes), "c2xb", "the last word counts");
        assert_eq!(wishes.take_first().unwrap().song, "c");
        assert_eq!(songs(&wishes), "2xb");
        wishes.take_back();
        assert_eq!(songs(&wishes), "c2xb");
        // Whoever joins the wish of somebody who was put first stays there, too.
        wishes.wish("z", guest("Dora"));
        let open = wishes.open().next().unwrap().id;
        wishes.prefer(open);
        assert_eq!(songs(&wishes), "c2xb", "she still waits for others");
        wishes.wish("z", guest("Emil"));
        assert_eq!(songs(&wishes), "zc2xb");
    }

    #[test]
    fn the_place_in_front_survives_when_two_wishes_become_one() {
        let mut wishes = Wishes::default();
        solo(&mut wishes, "Ada", &["a"]);
        for name in ["A", "B", "C", "D", "E", "F", "G"] {
            wishes.wish("x", guest(name));
        }
        wishes.alone("x", "g", true);
        let last = wishes.queue().last().unwrap().id;
        wishes.prefer(last);
        assert_eq!(queue(&wishes)[0], "x: G");
        for id in ["b", "c", "d", "e", "f"] {
            wishes.withdraw("x", id);
        }
        assert_eq!(queue(&wishes), ["x: A & G", "a: Ada"]);
    }

    #[test]
    fn later_means_behind_the_next_group() {
        let mut wishes = Wishes::default();
        assert_eq!(wishes.later(), None);
        for (song, name) in [("x", "Ada"), ("y", "Bob"), ("z", "Cleo")] {
            wishes.wish(song, guest(name));
            wishes.alone(song, &name.to_lowercase(), true);
        }
        wishes.take_first();
        assert_eq!(wishes.later().unwrap().song, "y");
        assert_eq!(queue(&wishes), ["x: Ada", "z: Cleo"]);
        assert_eq!(wishes.now.as_ref().unwrap().song, "y");
        wishes.count();
        wishes.leave_stage();
        wishes.take_first();
        wishes.take_first();
        // Nobody else waits, so the group stays.
        assert_eq!(wishes.later(), None);
        assert_eq!(wishes.now.as_ref().unwrap().song, "z");
    }

    #[test]
    fn only_a_song_that_was_sung_to_the_end_is_a_turn() {
        let mut wishes = Wishes::default();
        solo(&mut wishes, "Ada", &["1", "2"]);
        solo(&mut wishes, "Bob", &["b"]);
        wishes.take_first();
        assert_eq!(songs(&wishes), "b2", "as if she sang to the end");
        wishes.leave_stage();
        assert_eq!(songs(&wishes), "2b", "but she did not");
        // A medley is one turn.
        solo(&mut wishes, "Cleo", &["v+w"]);
        for _ in 0..3 {
            sing(&mut wishes);
        }
        for (name, song) in [("Cleo", "x"), ("Bob", "y"), ("Ada", "z")] {
            solo(&mut wishes, name, &[song]);
        }
        assert_eq!(songs(&wishes), "zyx");
        // A phone that was away keeps its turns, a new evening forgets them.
        wishes.forget("ada");
        solo(&mut wishes, "Dora", &["d"]);
        solo(&mut wishes, "Ada", &["z"]);
        assert_eq!(songs(&wishes), "dzyx");
        wishes.start_over();
        assert_eq!(songs(&wishes), "xydz", "only the first wishes count");
    }

    #[test]
    fn the_place_is_found_anew_when_a_wish_is_taken_back() {
        let mut wishes = Wishes::default();
        solo(&mut wishes, "Ada", &["1", "2"]);
        solo(&mut wishes, "Bob", &["b", "c"]);
        solo(&mut wishes, "Cleo", &["x"]);
        assert_eq!(songs(&wishes), "1bx2c");
        wishes.withdraw("b", "bob");
        assert_eq!(songs(&wishes), "1cx2");
        // Whoever follows the first guest brings the own place.
        sing(&mut wishes);
        wishes.wish("2", guest("Dora"));
        assert_eq!(songs(&wishes), "cx2");
        wishes.withdraw("2", "ada");
        wishes.alone("2", "dora", true);
        assert_eq!(queue(&wishes), ["2: Dora", "c: Bob", "x: Cleo"]);
    }

    /// Three guests always have five wishes, the others one, and a third of them comes
    /// late. Some sing along with others.
    #[test]
    fn an_evening_is_fair_also_with_eager_guests() {
        const GUESTS: usize = 14;
        const SONGS: usize = 60;
        for seed in 1..=40_u64 {
            let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut random = |below: usize| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 33) as usize % below
            };
            let come: Vec<_> = (0..GUESTS)
                .map(|at| if at % 3 == 2 { random(SONGS / 2) } else { 0 })
                .collect();
            let mut wishes = Wishes::default();
            let (mut wished, mut turns) = (0, [0; GUESTS]);
            let mut before: Vec<String> = Vec::new();
            for song in 0..SONGS {
                // Nobody knows who takes the phone first.
                let first = random(GUESTS);
                for at in (0..GUESTS).map(|at| (first + at) % GUESTS) {
                    let name = format!("guest{at}");
                    let own = |group: &&Group| group.guests[0].id == name;
                    let most = if at < 3 { MAX_WISHES } else { 1 };
                    while come[at] <= song && wishes.queue().filter(own).count() < most {
                        wished += 1;
                        solo(&mut wishes, &name, &[&wished.to_string()]);
                        let other = random(GUESTS);
                        if other != at && come[other] <= song && random(100) < 35 {
                            let other = format!("guest{other}");
                            assert!(wishes.wish(&wished.to_string(), guest(&other)));
                        }
                    }
                }
                let again = |group: &Group| group.guests.iter().any(|g| before.contains(&g.id));
                let others_wait = wishes.queue().any(|group| !again(group));
                let group = wishes.take_first().unwrap();
                assert!(
                    !(again(&group) && others_wait),
                    "evening {seed}, song {song}"
                );
                let owner: usize = group.guests[0].id["guest".len()..].parse().unwrap();
                turns[owner] += 1;
                before = group.guests.into_iter().map(|guest| guest.id).collect();
                wishes.count();
                wishes.leave_stage();
            }
            // Whoever was there from the beginning got about the same number of own songs,
            // however many wishes were open.
            let there = (0..GUESTS).filter(|&at| come[at] == 0);
            let own: Vec<i32> = there.map(|at| turns[at]).collect();
            let (least, most) = (own.iter().min().unwrap(), own.iter().max().unwrap());
            assert!(most - least <= 3, "evening {seed}: {turns:?}");
        }
    }
}
