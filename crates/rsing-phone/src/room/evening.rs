//! The guests and their wishes outlive the game: they are written down, and go on with the
//! phones that come back.

use std::collections::HashMap;

use rsing_library::saved_contests::SavedSong;
use rsing_library::saved_evening::{SavedGuest, SavedParty};

use super::{Entered, Hello, Inside, Phone, Room, MAX_PHONES};
use crate::wishes::Guest;

impl Room {
    /// Changes with everything that [`Room::party`] holds, but for the time that passes.
    pub fn revision(&self) -> u64 {
        self.inside().revision()
    }

    /// Everything about this evening that goes on after a restart.
    pub fn party(&self) -> SavedParty {
        let inside = self.inside();
        let here = inside.phones.iter().filter(|p| !p.vacant() && !p.absent);
        let phones = here.map(|phone| SavedGuest {
            id: phone.id.clone(),
            name: phone.name.clone(),
            signed: phone.signed.clone(),
            phone: true,
            organizer: phone.organizer,
            microphone: phone.microphone.clone(),
            profile: phone.profile.clone(),
        });
        let entered = inside.singers.iter().map(|singer| SavedGuest {
            id: singer.guest.id.clone(),
            name: singer.guest.name.clone(),
            microphone: singer.microphone.clone(),
            profile: singer.profile.clone(),
            ..SavedGuest::default()
        });
        let mut party = SavedParty {
            guests: phones.chain(entered).collect(),
            entered: inside.entered,
            ..SavedParty::default()
        };
        inside.wishes.save(&inside.songs, &mut party);
        party
    }

    /// The evening from before the restart goes on. Its phones are away until they connect
    /// again; some of them may be here already. `find` gives the id of a song of now. Wishes
    /// for songs that are gone go.
    pub fn resume(&self, party: &SavedParty, find: impl Fn(&SavedSong) -> Option<String>) {
        let now_ms = self.now_ms();
        let mut inside = self.inside();
        let mut guests = HashMap::new();
        for guest in &party.guests {
            let known = match guest.phone {
                true => inside.resume_phone(party, guest, now_ms),
                false => Some(inside.resume_singer(guest)),
            };
            guests.extend(known.map(|known| (guest.id.clone(), known)));
        }
        inside.entered = inside.entered.max(party.entered);
        inside.name_newcomers(&guests);
        let songs = inside.songs.clone();
        let wish = |wanted: &[SavedSong]| {
            let ids: Option<Vec<_>> = wanted.iter().map(&find).collect();
            Some(ids?.join("+")).filter(|wish| songs.has(wish))
        };
        inside.wishes.resume(party, &guests, wish);
        inside.others_revision += 1;
    }
}

impl Inside {
    /// The phone of `guest`: with the old id, or a new one that has come with this name.
    /// Otherwise the evening waits for it. `None` if there is no place.
    fn resume_phone(
        &mut self,
        party: &SavedParty,
        guest: &SavedGuest,
        now_ms: f64,
    ) -> Option<Guest> {
        let new = |phone: &Phone| !party.guests.iter().any(|guest| guest.id == phone.id);
        let name = guest.name.to_lowercase();
        let same_name = |phone: &Phone| {
            phone.connection.is_some() && new(phone) && phone.name.to_lowercase() == name
        };
        let find = |wanted: &dyn Fn(&Phone) -> bool| self.phones.iter().position(wanted);
        let place = find(&|phone| phone.id == guest.id).or_else(|| find(&same_name));
        let place = place.or_else(|| {
            let free = find(&Phone::vacant);
            free.or_else(|| (self.phones.len() < MAX_PHONES).then_some(self.phones.len()))
        })?;
        if self.phones.get(place).is_none_or(Phone::vacant) {
            let hello = Hello {
                id: &guest.id,
                name: match guest.signed.is_empty() {
                    true => &guest.name,
                    false => &guest.signed,
                },
                ..Hello::default()
            };
            let mut phone = Phone::new(&hello, guest.name.clone(), 0, 0.0);
            phone.connection = None;
            phone.absent = true;
            phone.input.set_here(false);
            phone.input.rest();
            match self.phones.get_mut(place) {
                Some(vacant) => *vacant = phone,
                None => self.phones.push(phone),
            }
        }
        let phone = &mut self.phones[place];
        if phone.absent {
            (phone.absent, phone.awaited) = (false, true);
            phone.entered_ms = now_ms;
        }
        if phone.id == guest.id {
            // Only somebody at the computer gives this role, and not to a name.
            phone.organizer |= guest.organizer;
            // Two guests of one name may have come back in another order.
            if phone.signed.to_lowercase() == guest.signed.to_lowercase() {
                phone.name.clone_from(&guest.name);
            }
        }
        if phone.profile.is_none() {
            phone.profile.clone_from(&guest.profile);
        }
        if phone.microphone.is_none() {
            phone.microphone.clone_from(&guest.microphone);
        }
        Some(Guest::new(phone.id.clone(), phone.name.clone()))
    }

    fn resume_singer(&mut self, singer: &SavedGuest) -> Guest {
        let guest = Guest::new(singer.id.clone(), singer.name.clone());
        self.singers.push(Entered {
            guest: guest.clone(),
            microphone: singer.microphone.clone(),
            profile: singer.profile.clone(),
        });
        guest
    }

    /// Whoever has come before the evening went on may have a name that belongs to somebody
    /// of it.
    fn name_newcomers(&mut self, guests: &HashMap<String, Guest>) {
        for place in 0..self.phones.len() {
            let phone = &self.phones[place];
            if phone.vacant() || phone.absent || guests.values().any(|g| g.id == phone.id) {
                continue;
            }
            let taken = |guest: &Guest| guest.name.to_lowercase() == phone.name.to_lowercase();
            if guests.values().any(taken) {
                let name = self.free_name(&phone.id, &phone.signed);
                self.phones[place].name = name;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{tests::hello, Order};
    use super::*;
    use crate::songs::{Shelves, Song, Songs};
    use rsing_library::stats::Person;

    /// The songs of the library, without those of `gone`.
    fn songs(gone: &[&str]) -> Songs {
        let song = |id: &str| Song {
            id: id.into(),
            title: format!("Title {id}"),
            artist: "Artist".into(),
            ..Song::default()
        };
        let ids = ["x", "y", "z"].into_iter().filter(|id| !gone.contains(id));
        Songs::new(ids.map(song).collect(), Shelves::default())
    }

    /// The room of a game that has just started. It remembers the phones that were
    /// microphones, and nobody is here.
    fn restarted(before: &Room, gone: &[&str]) -> Room {
        let room = Room::default();
        room.restore(before.register());
        room.set_songs(songs(gone));
        room.accept(true);
        room
    }

    fn by_key(song: &SavedSong) -> Option<String> {
        Some(song.key.clone())
    }

    fn enter(room: &Room, id: &str, name: &str) -> (usize, u64) {
        room.enter(hello(id, name)).unwrap()
    }

    fn party() -> Room {
        let room = Room::default();
        room.set_songs(songs(&[]));
        room.accept(true);
        room
    }

    /// Name, whether the phone is here, and whether it organizes.
    fn guests(room: &Room) -> Vec<(String, bool, bool)> {
        let singers = room.everybody().into_iter();
        singers.map(|s| (s.name, s.here, s.organizer)).collect()
    }

    fn queue(room: &Room) -> Vec<String> {
        let show = |g: crate::wishes::Group| format!("{}: {}", g.song, g.names().join(" & "));
        room.queue().into_iter().map(show).collect()
    }

    #[test]
    fn an_evening_goes_on_after_a_restart_with_everybody_and_their_wishes() {
        let room = party();
        let (ada, one) = enter(&room, "a", "Alex");
        let (bob, two) = enter(&room, "b", "Alex");
        let (cleo, three) = enter(&room, "c", "Cleo");
        room.toggle_organizer("a");
        room.organize(ada, one, Order::Add { name: "Opa".into() });
        for (place, connection, song) in [(cleo, three, "y"), (ada, one, "x"), (bob, two, "x")] {
            assert!(room.wish(place, connection, song));
        }
        room.alone(cleo, three, "y", true);
        room.wish(bob, two, "z");
        // Cleo has sung, and Alex and the other one stand on the stage.
        assert_eq!(room.take_group().unwrap().song, "y");
        room.count_songs();
        room.leave_stage();
        room.wish(cleo, three, "z");
        room.alone(cleo, three, "z", false);
        assert_eq!(room.take_group().unwrap().song, "x");
        let party = room.party();

        let after = restarted(&room, &[]);
        after.resume(&party, by_key);
        let away = |name: &str, organizer| (name.to_string(), false, organizer);
        let opa = ("Opa".to_string(), true, false);
        assert_eq!(
            guests(&after),
            [
                away("Alex", true),
                away("Alex 2", false),
                away("Cleo", false),
                opa
            ]
        );
        assert_eq!(
            queue(&after),
            ["x: Alex & Alex 2", "z: Alex 2 & Cleo"],
            "who stood on the stage sings first"
        );
        assert_eq!(after.board().sung.get("y"), Some(&1));
        // They come in another order and are the same people.
        let (b, two) = enter(&after, "b", "Alex");
        let (a, one) = enter(&after, "a", "Alex");
        let name = |place, connection| {
            let pong = after.answer(place, connection, 0.0, None, None).unwrap();
            (pong.name, pong.board.unwrap().organizer)
        };
        assert_eq!(name(b, two), ("Alex 2".to_string(), false));
        assert_eq!(name(a, one), ("Alex".to_string(), true));
        // Cleo sang last, so she is behind somebody new.
        let new = enter(&after, "d", "Dora");
        after.organize(
            a,
            one,
            Order::Add {
                name: "Emil".into(),
            },
        );
        assert_eq!(after.everybody().last().unwrap().id, "singer 2");
        assert!(after.wish(new.0, new.1, "y"));
        assert_eq!(after.party().turns.get("c"), Some(&1));
        // Written down again, nothing has changed but the time.
        let again = restarted(&room, &[]);
        again.resume(&party, by_key);
        let (mut one, mut two) = (again.party(), party);
        for party in [&mut one, &mut two] {
            let singers = party.wishes.iter_mut().flat_map(|wish| &mut wish.singers);
            singers.for_each(|singer| singer.waited_ms = 0);
        }
        assert_eq!(one, two);
    }

    #[test]
    fn a_phone_with_a_new_id_finds_its_guest_by_the_name() {
        let room = party();
        let (ada, one) = enter(&room, "a", "Ada");
        let bob = enter(&room, "b", "Bob");
        room.toggle_organizer("a");
        room.toggle_organizer("b");
        room.wish(ada, one, "x");
        room.alone(ada, one, "x", true);
        room.wish(bob.0, bob.1, "y");
        let party = room.party();

        let after = restarted(&room, &[]);
        // Ada comes before somebody goes on with the evening, Bob comes later. The computer
        // has another address now, so both have a new id.
        let ada = enter(&after, "newa", "ada");
        after.resume(&party, by_key);
        assert_eq!(queue(&after), ["x: ada"]);
        let mine = |(place, connection): (usize, u64)| {
            let pong = after.answer(place, connection, 0.0, None, None).unwrap();
            let board = pong.board.unwrap();
            let all = board.queue.iter().chain(&board.open);
            let own = all.filter(|wish| wish.mine).count();
            (own, board.organizer)
        };
        assert_eq!(mine(ada), (1, false), "a name is not enough to organize");
        let bob = enter(&after, "newb", "Bob");
        assert_eq!(mine(bob), (1, false));
        assert_eq!(after.everybody().len(), 2);
        assert!(after.withdraw(bob.0, bob.1, "y"));
        assert_eq!(mine(bob), (0, false));
    }

    #[test]
    fn whoever_came_before_gives_the_name_back() {
        let room = party();
        enter(&room, "a", "Alex");
        enter(&room, "b", "Alex");
        let party = room.party();
        let after = restarted(&room, &[]);
        // Alone, everybody is Alex.
        let second = enter(&after, "b", "Alex");
        let stranger = enter(&after, "c", "Alex 2");
        after.resume(&party, by_key);
        let name = |(place, connection): (usize, u64)| {
            let pong = after.answer(place, connection, 0.0, None, None);
            pong.unwrap().name
        };
        assert_eq!(name(second), "Alex 2");
        assert_eq!(name(stranger), "Alex 2 2");
        assert_eq!(guests(&after).len(), 3);
    }

    #[test]
    fn wishes_for_songs_that_are_gone_go_and_songs_with_a_new_key_stay() {
        let room = party();
        let ada = enter(&room, "a", "Ada");
        for song in ["x", "y", "z"] {
            room.wish(ada.0, ada.1, song);
        }
        let party = room.party();
        assert_eq!(party.wishes[1].songs[0].title, "Title y");
        let after = restarted(&room, &["x", "z"]);
        after.resume(&party, |song| match song.key.as_str() {
            // The chart has changed, and the names have found it.
            "z" => Some("y".into()),
            key => Some(key.into()),
        });
        let open: Vec<_> = after.board().open.into_iter().map(|g| g.song).collect();
        assert_eq!(open, ["y"], "nobody wants the same song twice");
    }

    #[test]
    fn the_time_that_somebody_has_waited_goes_on() {
        let room = party();
        let ada = enter(&room, "a", "Ada");
        room.wish(ada.0, ada.1, "x");
        let mut party = room.party();
        // Longer than this computer has been on.
        party.wishes[0].singers[0].waited_ms = 400 * 24 * 3_600_000;
        let after = restarted(&room, &[]);
        after.resume(&party, by_key);
        let waits_ms = after.board().open[0].waits_ms;
        assert!((400 * 24 * 3_600_000..401 * 24 * 3_600_000).contains(&waits_ms));
        assert!(after.party().wishes[0].singers[0].waited_ms >= waits_ms);
    }

    #[test]
    fn somebody_whose_profile_is_deleted_stays_as_a_guest() {
        let room = party();
        enter(&room, "a", "Ada");
        let person = Person {
            id: Some("p1".into()),
            name: "Ada L.".into(),
        };
        room.set_profiles(vec![person.clone()]);
        room.assign_profile("a", person.id.clone());
        let party = room.party();
        let after = restarted(&room, &[]);
        after.resume(&party, by_key);
        after.set_profiles(vec![person.clone()]);
        assert_eq!(after.everybody()[0].profile, Some(person));
        after.set_profiles(Vec::new());
        assert_eq!(after.everybody()[0].profile, None);
        assert_eq!(after.everybody()[0].name, "Ada");
    }
}
