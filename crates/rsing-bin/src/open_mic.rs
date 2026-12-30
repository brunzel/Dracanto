//! The party mode Open Mic, see [`rsing_ui::open_mic`]: it opens the door for the phones,
//! brings the groups from the queue on the stage, checks their microphones until somebody
//! starts the song, and keeps the standings after every round.

use std::collections::HashMap;

use super::*;
use crate::song_select::level;
use rsing_library::stats::Person;
use rsing_library::GroupBy;
use rsing_phone::songs::{parts, Shelf, Shelves, Song, Songs};
use rsing_phone::wishes::{Group, Shown};
use rsing_platform::mic::{MicState, MAX_PLAYERS};
use rsing_ui::open_mic::{self as page, Entry, Guest, Target};
use rsing_ui::{Group as SongGroup, ListContext, SongSelectState};

/// How often the game looks for a network while it has none.
const RETRY_MS: f64 = 3_000.0;
/// So long after the beginning of the check, a tap on a phone still meant the group.
const CHECK_MS: f64 = 1_000.0;
const GONE: &str = "This song is no longer in the library.";
const PRINTED: &str = "The picture is open in your browser. Print it there.";
const NOT_PRINTED: &str = "The picture could not be opened.";
const SILENT: &str = "Nothing arrives yet";
const UNDECIDED: &str = "Turn the microphone on, on the phone";

#[derive(Default)]
pub(super) struct OpenMic {
    pub page: page::OpenMic,
    /// The group whose microphones are checked, and since when.
    pub check: Option<(Group, f64)>,
    /// The places of the songs in the library, by their ids for the phones.
    songs: HashMap<String, usize>,
    /// The profiles of the statistics, for guests who have one.
    pub profiles: Vec<Person>,
    /// The id of the guest who gets a profile now.
    assigned: String,
    /// Without a network, since the last try.
    alone_ms: f64,
}

/// What is known about the microphone of one singer before the song.
fn check_of(state: MicState, heard: bool) -> Result<(), &'static str> {
    match rsing_ui::mic_test::mic_notice(state) {
        Some(notice) => Err(notice),
        // It may still be opening.
        None if !heard => Err(SILENT),
        None => Ok(()),
    }
}

impl App {
    pub(super) fn open_open_mic(&mut self) {
        self.leave_modes();
        self.open_mic.page.running = true;
        self.open_mic.page.notice = None;
        self.game.state = AppState::OpenMic;
        self.connect_phones();
        self.offer_songs();
        self.statistics.ask_open_profiles();
    }

    /// The statistics know these profiles. The organizer can give them to guests.
    pub(super) fn offer_profiles(&mut self, profiles: Vec<Person>) {
        let shown = |person: &Person| {
            let same = profiles.iter().filter(|other| other.name == person.name);
            let mut shown = person.clone();
            if let (true, Some(id)) = (same.count() > 1, &person.id) {
                let short = rsing_library::stats::short_id(id);
                shown.name = format!("{short} · {}", person.name);
            }
            shown
        };
        let shown = profiles.iter().map(shown).collect();
        if let Some(room) = self.phone_desk.room() {
            room.set_profiles(shown);
        }
        self.open_mic.profiles = profiles;
    }

    /// The guest whose profile is chosen on the page of the profiles.
    pub(super) fn assigned_guest(&self) -> String {
        let guests = self.phone_guests();
        let guest = guests
            .iter()
            .find(|guest| guest.id == self.open_mic.assigned);
        guest.map_or(String::new(), |guest| guest.name.clone())
    }

    /// The results of the guest belong to this person from now on, or to the name.
    pub(super) fn assign_profile(&mut self, person: Person) {
        let new = |known: &&Person| known.id == person.id;
        if person.id.is_some() && !self.open_mic.profiles.iter().any(|p| new(&p)) {
            let mut profiles = self.open_mic.profiles.clone();
            profiles.push(person.clone());
            self.offer_profiles(profiles);
        }
        if let Some(room) = self.phone_desk.room() {
            room.assign_profile(&self.open_mic.assigned, person.id);
        }
    }

    /// Whose results the singers of a group sing: a profile, or only a name.
    fn people_of(&self, group: &Group) -> Vec<Person> {
        let everybody = self.phone_desk.room().map(|room| room.everybody());
        let everybody = everybody.unwrap_or_default();
        let person = |guest: &rsing_phone::wishes::Guest| {
            let singer = everybody.iter().find(|singer| singer.id == guest.id);
            let id = singer.and_then(|singer| singer.profile.as_ref()?.id.as_ref());
            let mut profiles = self.open_mic.profiles.iter();
            let known = profiles.find(|person| id.is_some() && person.id.as_ref() == id);
            known.cloned().unwrap_or(Person::guest(guest.name.clone()))
        };
        group.guests.iter().map(person).collect()
    }

    /// Tell the phones which songs there are.
    pub(super) fn offer_songs(&mut self) {
        let library = &self.game.library;
        // While the first library is read, no wish is one for a song that is gone.
        if library.is_empty() && self.library_reading.is_some() {
            return;
        }
        let suits =
            |song: &&rsing_library::SongIndexEntry| rsing_ui::song_list::suits_challenge(song);
        let tagged_only = self.settings.medley_tagged;
        let (history, level) = (self.statistics.songs.as_ref(), level(&self.settings));
        let best = |key: &str| Some(history?.get(key)?.top(level)?.score);
        let songs = library.iter().filter(suits).map(|song| Song {
            id: song.facts.key.clone(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            duet: song.facts.duet,
            medley: rsing_ui::song_list::suits_medley(song, tagged_only),
            preview: song.metadata.preview_start,
            audio: song.audio.as_ref().map(|name| song.folder.join(name)),
            video: song.video.as_ref().map(|name| song.folder.join(name)),
            cover: song.cover.clone(),
            video_gap: song.metadata.video_gap,
            year: song.metadata.year,
            length_ms: song.facts.length_ms,
            best: best(&song.facts.key),
            chart: song.txt_path.clone(),
            lyrics: song.lyrics.clone(),
        });
        let songs = songs.collect();
        self.open_mic.songs.clear();
        for (index, song) in library.iter().enumerate() {
            let key = song.facts.key.clone();
            self.open_mic.songs.entry(key).or_insert(index);
        }
        if let Some(room) = self.phone_desk.room() {
            room.set_songs(Songs::new(songs, self.shelves()));
        }
    }

    /// Everything that the song list can show, for browsing on the phones. The playlists
    /// are only read.
    fn shelves(&self) -> Shelves {
        let library = &self.game.library;
        let mut list = SongSelectState::for_challenge(library);
        list.playlists = self.listed_songs();
        let context = ListContext {
            favourites: &self.settings.favourites,
            history: self.statistics.songs.as_ref(),
            level: level(&self.settings),
            now: rsing_library::stats::now(),
        };
        list.refresh(library, &context);
        let mut all = Vec::new();
        // The page on the phone does not know the groups by medley part.
        let known = |by: &GroupBy| *by != GroupBy::Medley;
        for by in GroupBy::ALL.into_iter().filter(known) {
            list.set_grouping(by, library);
            for (group, songs) in list.shelves() {
                let own = group.shares_library();
                // Those in front are the same in every grouping.
                if *group == SongGroup::All || (!own && by != GroupBy::ALL[0]) {
                    continue;
                }
                let (kind, label) = match group {
                    SongGroup::Playlist { name, .. } => ("playlist", name.as_str()),
                    SongGroup::Folder(name) if name == rsing_library::UNCATEGORIZED => ("", ""),
                    SongGroup::Folder(name) => ("", name.as_str()),
                    SongGroup::Shared { label, .. } => ("", label.as_str()),
                    smart => (smart.code().trim_start_matches('/'), ""),
                };
                let key = |&index: &usize| library[index].facts.key.clone();
                all.push(Shelf {
                    by: if own { by.code() } else { "" }.to_string(),
                    kind: kind.to_string(),
                    label: label.to_string(),
                    songs: songs.iter().map(key).collect(),
                });
            }
        }
        Shelves {
            all,
            by: Some(self.settings.group_by)
                .filter(known)
                .unwrap_or_default()
                .code()
                .to_string(),
            sort: self.settings.song_sort.code().to_string(),
        }
    }

    /// The name of a song or a medley on the screen.
    fn wish_label(&self, wish: &str) -> String {
        let title = |id: &str| {
            let song = self.open_mic.songs.get(id);
            let song = song.and_then(|&index| self.game.library.get(index));
            song.map(|song| (song.title.clone(), song.artist.clone()))
        };
        let titles: Vec<_> = parts(wish).filter_map(title).collect();
        match titles.as_slice() {
            [(title, artist)] => format!("{title} · {artist}"),
            titles => {
                let titles: Vec<_> = titles.iter().map(|(title, _)| title.as_str()).collect();
                format!("{}: {}", tr("Medley"), titles.join(", "))
            }
        }
    }

    pub(super) fn open_mic_key(&mut self, key: KeyCode) {
        let target = match key {
            KeyCode::Enter | KeyCode::NumpadEnter => Target::Start,
            KeyCode::Tab => Target::Table,
            KeyCode::ArrowLeft => Target::Rounds(-1),
            KeyCode::ArrowRight => Target::Rounds(1),
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let last = self.phone_guests().len().saturating_sub(1);
                let guest = &mut self.open_mic.page.guest;
                *guest = match key {
                    KeyCode::ArrowUp => guest.saturating_sub(1),
                    _ => (*guest + 1).min(last),
                };
                return;
            }
            KeyCode::Space => Target::Organizer(self.open_mic.page.guest),
            KeyCode::F2 => Target::Profile(self.open_mic.page.guest),
            KeyCode::Delete | KeyCode::Backspace => Target::Dissolve,
            KeyCode::KeyP => Target::Print,
            KeyCode::Escape => Target::Back,
            _ => return,
        };
        self.open_mic_target(target);
    }

    fn phone_guests(&self) -> Vec<rsing_phone::wishes::Singer> {
        let everybody = self.phone_desk.room().map(|room| room.everybody());
        let mut everybody = everybody.unwrap_or_default();
        everybody.retain(|singer| singer.phone);
        everybody
    }

    pub(super) fn open_mic_target(&mut self, target: Target) {
        self.open_mic.page.notice = None;
        match target {
            Target::Start if self.open_mic.check.is_some() => self.start_group(),
            // Going on without an end is a decision of its own.
            Target::Start if self.open_mic.page.finished() => self.open_mic.page.rounds = None,
            Target::Start => self.check_next_group(),
            Target::Table => self.open_mic.page.table ^= true,
            Target::Rounds(delta) => self.open_mic.page.change_rounds(delta),
            Target::StartOver => {
                self.open_mic.page.start_over();
                if let Some(room) = self.phone_desk.room() {
                    room.start_over();
                }
            }
            Target::Print => self.print_picture(),
            Target::Organizer(guest) => {
                self.open_mic.page.guest = guest;
                if let (Some(room), Some(guest)) =
                    (self.phone_desk.room(), self.phone_guests().get(guest))
                {
                    room.toggle_organizer(&guest.id);
                }
            }
            Target::Profile(guest) => {
                self.open_mic.page.guest = guest;
                let guest = self.phone_guests().into_iter().nth(guest);
                if let Some(guest) = guest.filter(|_| self.open_mic.check.is_none()) {
                    self.open_mic.assigned = guest.id;
                    self.open_profiles();
                }
            }
            Target::Dissolve => {
                if let Some(room) = self.phone_desk.room() {
                    if self.open_mic.check.is_none() {
                        room.queue()
                            .first()
                            .inspect(|group| room.dissolve_group(group.id));
                    }
                }
            }
            Target::Back if self.open_mic.check.take().is_some() => {
                if let Some(room) = self.phone_desk.room() {
                    room.return_group();
                }
            }
            Target::Back => {
                // The standings stay for whoever comes back.
                self.open_mic.page.running = false;
                self.game.state = AppState::PartyMenu;
            }
        }
    }

    /// The next group comes to the stage; first their microphones have to work.
    fn check_next_group(&mut self) {
        let group = self.phone_desk.room().and_then(|room| room.take_group());
        let Some(group) = group else {
            return;
        };
        let known = |id| self.open_mic.songs.contains_key(id);
        if !parts(&group.song).all(known) {
            self.open_mic.page.notice = Some(GONE);
            return self.leave_open_stage();
        }
        self.game.confirm_players(group.names());
        self.game.state = AppState::OpenMic;
        self.setup_mic = None;
        self.open_mic.page.table = false;
        self.open_mic.check = Some((group, 0.0));
    }

    /// Everybody whose microphone is checked, with what is wrong with it.
    fn checked(&self) -> Vec<(String, Result<(), &'static str>)> {
        let singers = &self.game.players.names;
        let undecided = self.phone_desk.room().map(|room| room.undecided(singers));
        let undecided = undecided.unwrap_or_default();
        let check = |(player, name): (usize, &String)| {
            let mic = self.setup_mic.as_ref();
            let state = mic.map_or(MicState::Works, |mic| mic.states[player]);
            let heard = mic.is_some_and(|mic| mic.heard[player]);
            // Without a choice, somebody would sing into a microphone of the computer
            // without knowing it.
            let waits = undecided.iter().find(|(other, _)| other == name);
            let checked = match waits {
                Some((_, MicState::Off)) => Err(UNDECIDED),
                Some((_, state)) => check_of(*state, false),
                None => check_of(state, heard),
            };
            (name.clone(), checked)
        };
        singers
            .iter()
            .take(MAX_PLAYERS)
            .enumerate()
            .map(check)
            .collect()
    }

    fn start_group(&mut self) {
        let Some((group, _)) = self.open_mic.check.take() else {
            return;
        };
        let place = |id| self.open_mic.songs.get(id).copied();
        let songs: Vec<_> = parts(&group.song).filter_map(place).collect();
        let names = group.names();
        self.statistics.roster = self.people_of(&group);
        self.game.confirm_players(names);
        self.medley.enabled = songs.len() > 1;
        if self.medley.enabled {
            self.start_medley_round(songs);
        } else if let Some(&song) = songs.first() {
            self.game.select_song(song);
        }
    }

    /// Once per frame.
    pub(super) fn follow_open_mic(&mut self, dt_ms: f64) {
        self.tell_check();
        let on_page = self.game.state == AppState::OpenMic;
        if let Some(room) = self.phone_desk.room() {
            room.accept(self.open_mic.page.running);
            // A wish to start during a song is not kept for later.
            let start = room.wants_start();
            if start && on_page && !self.open_mic.page.finished() {
                match &self.open_mic.check {
                    None => self.check_next_group(),
                    // The first of two quick taps has just begun the check.
                    Some((_, age_ms)) if *age_ms >= CHECK_MS => self.start_group(),
                    Some(_) => {}
                }
            }
        }
        // A phone may have started the song just now: its group stays on the stage.
        if self.game.state != AppState::OpenMic {
            return;
        }
        if self.phone_desk.phones().is_none() {
            self.open_mic.alone_ms += dt_ms;
            if self.open_mic.alone_ms >= RETRY_MS {
                self.open_mic.alone_ms = 0.0;
                self.connect_phones();
            }
        }
        if self.open_mic.check.is_none() {
            // However the song ended.
            self.medley.enabled = false;
            self.leave_open_stage();
        }
        // Even if everything works, a person starts the song: singers warm up first.
        if let Some((_, age_ms)) = &mut self.open_mic.check {
            *age_ms += dt_ms;
        }
    }

    /// Tell the phones how the microphones on the stage do.
    fn tell_check(&self) {
        let checks = self.checked_players().is_some();
        let check = checks.then(|| {
            let state = |(name, check): (String, Result<(), _>)| rsing_phone::wishes::Check {
                name,
                ready: check.is_ok(),
            };
            self.checked().into_iter().map(state).collect()
        });
        if let Some(room) = self.phone_desk.room() {
            room.set_check(check);
        }
    }

    /// How many microphones listen on this page.
    pub(super) fn checked_players(&self) -> Option<usize> {
        let checks = self.game.state == AppState::OpenMic && self.open_mic.check.is_some();
        checks.then_some(self.game.session.num_players)
    }

    /// The round was sung to its end, and [`App::results`] has everybody's points.
    pub(super) fn record_open_round(&mut self) {
        if !self.open_mic.page.running {
            return;
        }
        // Without a microphone, there is nothing to count.
        let rows = self.results.iter().filter(|row| !row.mic_failed);
        let points: Vec<_> = rows.map(|row| (row.name.clone(), row.score)).collect();
        let song = if self.medley.enabled {
            tr("Medley").to_string()
        } else {
            self.game
                .selected_song()
                .map_or(String::new(), |song| song.title.clone())
        };
        self.open_mic.page.record(&song, &points);
        if let Some(room) = self.phone_desk.room() {
            room.count_songs();
        }
    }

    /// Back to the page of the mode, however the song ended. Returns whether it runs.
    pub(super) fn return_to_open_mic(&mut self) -> bool {
        if self.open_mic.page.running {
            self.game.state = AppState::OpenMic;
        }
        self.open_mic.page.running
    }

    fn leave_open_stage(&self) {
        if let Some(room) = self.phone_desk.room() {
            room.leave_stage();
        }
    }

    /// Open a page with the picture where it can be printed.
    fn print_picture(&mut self) {
        let Some(phones) = self.phone_desk.phones() else {
            return;
        };
        let lines = [tr(page::SCAN), &phones.shared().address];
        let folder = rsing_platform::config::user_config_dir().join("phones");
        let path = folder.join("picture.html");
        let shown = phones
            .poster(&format!("Dracanto · {}", tr(page::SING_WITH_PHONE)), &lines)
            .and_then(|html| std::fs::write(&path, html).map_err(|e| e.to_string()))
            .and_then(|()| rsing_platform::folders::open(&path).map_err(|e| e.to_string()));
        match shown {
            Ok(()) => self.tools.say(tr(PRINTED).to_string(), false),
            Err(error) => {
                eprintln!("[phones] {error}");
                self.tools.say(tr(NOT_PRINTED).to_string(), true);
            }
        }
    }

    /// What the page shows in this frame.
    pub(super) fn open_mic_party(&self) -> page::Party {
        if self.game.state != AppState::OpenMic {
            return page::Party::default();
        }
        let room = self.phone_desk.room();
        let board = room.map(|room| room.board()).unwrap_or_default();
        let entry = |shown: &Shown| Entry {
            song: self.wish_label(&shown.song),
            names: shown.names.join(" & "),
            waits_ms: shown.waits_ms,
        };
        let now_ms = rsing_platform::mic::clock_ms();
        let check = self.open_mic.check.as_ref().map(|(group, _)| {
            let mic = self.setup_mic.as_ref();
            let levels = mic.map(|mic| &mic.levels);
            let trace = |player: usize| mic.map(|mic| &mic.traces[player]);
            let singers = self.checked().into_iter().enumerate();
            page::Check {
                song: self.wish_label(&group.song),
                singers: singers
                    .map(|(player, (name, check))| page::Checked {
                        name,
                        microphone: self
                            .player_inputs
                            .of(player)
                            .map_or(String::new(), |input| input.0.clone()),
                        level: levels.map_or(0.0, |levels| levels[player]),
                        sung: trace(player).map_or(Vec::new(), |trace| trace.lines(now_ms)),
                        note: trace(player)
                            .and_then(|trace| trace.pitch(now_ms))
                            .map(rsing_pitch::pitch_to_note),
                        problem: check.err(),
                    })
                    .collect(),
            }
        });
        page::Party {
            connected: room.map_or(0, |room| room.connected()),
            queue: board.queue.iter().map(entry).collect(),
            open: board.open.iter().map(entry).collect(),
            guests: self
                .phone_guests()
                .into_iter()
                .map(|singer| Guest {
                    name: singer.name,
                    here: singer.here,
                    organizer: singer.organizer,
                    profile: singer.profile.map(|person| person.name),
                })
                .collect(),
            check,
        }
    }
}

#[cfg(test)]
#[path = "open_mic_tests.rs"]
pub(super) mod tests;
