//! Who wants to sing what. People with the same wish are a group, and groups sing in the
//! order in which they found each other. Until then, others can join them.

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
}

struct Wish {
    song: String,
    guest: Guest,
}

/// Two or more who sing a song together, or whoever the organizer gave it to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: u64,
    pub song: String,
    /// In the order in which they came.
    pub guests: Vec<Guest>,
}

impl Group {
    fn has(&self, id: &str) -> bool {
        self.guests.iter().any(|guest| guest.id == id)
    }

    fn full(&self) -> bool {
        self.guests.len() >= MAX_SINGERS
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
    pub organizer: bool,
    /// Wishes count: the game is in the mode for them.
    pub accepting: bool,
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
}

/// Device and channel.
pub type Microphone = (String, i64);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    /// Of a group.
    #[serde(default)]
    pub id: u64,
    pub song: String,
    pub names: Vec<String>,
    /// The phone that asks takes part.
    pub mine: bool,
}

#[derive(Default)]
pub struct Wishes {
    /// The oldest first.
    open: Vec<Wish>,
    queue: Vec<Group>,
    now: Option<Group>,
    /// How often somebody has found others.
    found: u64,
    revision: u64,
    groups: u64,
}

impl Wishes {
    /// `guest` wants to sing `song`: with a group that waits for the stage, or else with
    /// whoever has waited longest for it. Returns whether the wish counts.
    pub fn wish(&mut self, song: &str, guest: Guest) -> bool {
        let known = self
            .queue
            .iter()
            .any(|g| g.song == song && g.has(&guest.id));
        let mut open = self.open.iter();
        if known || open.any(|w| w.song == song && w.guest.id == guest.id) {
            return false;
        }
        let mut groups = self.queue.iter_mut();
        if let Some(group) = groups.find(|group| group.song == song && !group.full()) {
            group.guests.push(guest);
            self.found += 1;
        } else if let Some(first) = self.open.iter().position(|wish| wish.song == song) {
            let first = self.open.remove(first);
            self.groups += 1;
            self.queue.push(Group {
                id: self.groups,
                song: first.song,
                guests: vec![first.guest, guest],
            });
            self.found += 1;
        } else {
            let own = self.open.iter().filter(|wish| wish.guest.id == guest.id);
            if own.count() >= MAX_WISHES {
                return false;
            }
            let song = song.to_string();
            self.open.push(Wish { song, guest });
        }
        self.revision += 1;
        true
    }

    /// The organizer lets `guests` sing `song`, also a single one.
    pub fn assign(&mut self, song: &str, mut guests: Vec<Guest>) {
        guests.truncate(MAX_SINGERS);
        if guests.is_empty() {
            return;
        }
        // Their own wishes for this song are fulfilled.
        self.open.retain(|wish| {
            wish.song != song || !guests.iter().any(|guest| guest.id == wish.guest.id)
        });
        self.groups += 1;
        self.found += 1;
        self.revision += 1;
        self.queue.push(Group {
            id: self.groups,
            song: song.to_string(),
            guests,
        });
    }

    /// The organizer takes a group off the list.
    pub fn dissolve(&mut self, id: u64) {
        let before = self.queue.len();
        self.queue.retain(|group| group.id != id);
        self.revision += u64::from(before != self.queue.len());
    }

    /// A group sings before all others.
    pub fn prefer(&mut self, id: u64) {
        if let Some(at) = self.queue.iter().position(|group| group.id == id) {
            self.queue[..=at].rotate_right(1);
            self.revision += 1;
        }
    }

    /// Take a wish back. Who remains alone waits again, before everybody else.
    pub fn withdraw(&mut self, song: &str, id: &str) {
        self.remove(id, |wanted| wanted == song);
    }

    /// Somebody is gone.
    pub fn forget(&mut self, id: &str) {
        self.remove(id, |_| true);
    }

    fn remove(&mut self, id: &str, concerns: impl Fn(&str) -> bool) {
        let before = self.open.len();
        self.open
            .retain(|wish| wish.guest.id != id || !concerns(&wish.song));
        let mut changed = before != self.open.len();
        let mut alone = Vec::new();
        self.queue.retain_mut(|group| {
            if !group.has(id) || !concerns(&group.song) {
                return true;
            }
            changed = true;
            group.guests.retain(|guest| guest.id != id);
            if group.guests.len() == 1 {
                alone.push((group.song.clone(), group.guests.remove(0)));
            }
            !group.guests.is_empty()
        });
        for (song, guest) in alone.into_iter().rev() {
            // Somebody else may want the same song by now.
            let wanted = self.open.iter().any(|wish| wish.song == song)
                || self.queue.iter().any(|g| g.song == song && !g.full());
            if wanted {
                self.wish(&song, guest);
            } else {
                self.open.insert(0, Wish { song, guest });
            }
        }
        if changed {
            self.revision += 1;
        }
    }

    /// Drop everything that `keeps` refuses: songs that are gone.
    pub fn keep_songs(&mut self, keeps: impl Fn(&str) -> bool) {
        self.open.retain(|wish| keeps(&wish.song));
        self.queue.retain(|group| keeps(&group.song));
        self.revision += 1;
    }

    pub fn rename(&mut self, id: &str, name: &str) {
        let open = self.open.iter_mut().map(|wish| &mut wish.guest);
        let groups = self.queue.iter_mut().chain(self.now.as_mut());
        let guests = open.chain(groups.flat_map(|group| group.guests.iter_mut()));
        for guest in guests.filter(|guest| guest.id == id && guest.name != name) {
            guest.name = name.to_string();
            self.revision += 1;
        }
    }

    pub fn queue(&self) -> &[Group] {
        &self.queue
    }

    pub fn found(&self) -> u64 {
        self.found
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The first group goes on the stage.
    pub fn take_first(&mut self) -> Option<Group> {
        if self.queue.is_empty() {
            return None;
        }
        self.revision += 1;
        let group = self.queue.remove(0);
        self.now = Some(group.clone());
        Some(group)
    }

    /// The group on the stage does not sing now, but as soon as possible.
    pub fn take_back(&mut self) {
        if let Some(group) = self.now.take() {
            self.queue.insert(0, group);
            self.revision += 1;
        }
    }

    /// The first group gives way to all others.
    pub fn postpone_first(&mut self) {
        if self.queue.len() > 1 {
            self.queue.rotate_left(1);
            self.revision += 1;
        }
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
        };
        let wish = |wish: &Wish| Shown {
            id: 0,
            song: wish.song.clone(),
            names: vec![wish.guest.name.clone()],
            mine: wish.guest.id == id,
        };
        Board {
            revision: self.revision,
            songs,
            open: self.open.iter().map(wish).collect(),
            queue: self.queue.iter().map(group).collect(),
            now: self.now.as_ref().map(group),
            ..Board::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guest(name: &str) -> Guest {
        Guest {
            id: name.to_lowercase(),
            name: name.into(),
        }
    }

    fn queue(wishes: &Wishes) -> Vec<String> {
        let show = |p: &Group| format!("{}: {}", p.song, p.names().join(" & "));
        wishes.queue().iter().map(show).collect()
    }

    fn open(wishes: &Wishes) -> Vec<String> {
        let show = |w: &Wish| format!("{}: {}", w.song, w.guest.name);
        wishes.open.iter().map(show).collect()
    }

    #[test]
    fn the_same_wish_makes_a_pair_with_whoever_waits_longest() {
        let mut wishes = Wishes::default();
        assert!(wishes.wish("x", guest("Ada")));
        assert!(!wishes.wish("x", guest("Ada")), "not with oneself");
        assert!(wishes.wish("y", guest("Bob")));
        assert!(wishes.wish("x", guest("Cleo")));
        assert_eq!(queue(&wishes), ["x: Ada & Cleo"]);
        assert_eq!(open(&wishes), ["y: Bob"]);
        assert!(!wishes.wish("x", guest("Ada")), "sings it already");
        assert_eq!(wishes.found(), 1);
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
            ["x: A & C & D & E & F"],
            "they stay together"
        );
        wishes.wish("x", guest("H"));
        assert_eq!(queue(&wishes), ["x: A & C & D & E & F & H"]);
        wishes.wish("x", guest("I"));
        assert_eq!(queue(&wishes)[1], "x: G & I");
    }

    #[test]
    fn who_remains_alone_waits_first() {
        let mut wishes = Wishes::default();
        for (song, name) in [("x", "Ada"), ("x", "Bob"), ("y", "Cleo")] {
            wishes.wish(song, guest(name));
        }
        wishes.withdraw("y", "ada");
        assert_eq!(queue(&wishes).len(), 1, "another song");
        wishes.withdraw("x", "ada");
        assert!(queue(&wishes).is_empty());
        assert_eq!(open(&wishes), ["x: Bob", "y: Cleo"]);
        wishes.wish("x", guest("Ada"));
        wishes.forget("bob");
        assert_eq!(open(&wishes), ["x: Ada", "y: Cleo"]);
    }

    #[test]
    fn a_pair_goes_on_the_stage_and_leaves_it() {
        let mut wishes = Wishes::default();
        for (song, name) in [("x", "A"), ("x", "B"), ("y", "C"), ("y", "D")] {
            wishes.wish(song, guest(name));
        }
        wishes.postpone_first();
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
        let last = wishes.queue()[1].id;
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
        wishes.wish("8", guest("Bob"));
        assert!(wishes.wish("8", guest("Ada")));
        assert_eq!(queue(&wishes), ["8: Bob & Ada"]);
    }
}
