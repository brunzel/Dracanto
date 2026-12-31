//! Who is connected, and what their phones have reported.

mod evening;
mod reference;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use rsing_library::stats::Person;
use rsing_platform::mic::{self, RemoteInput, RemotePitch};
use rsing_scoring::delay_tones::{evaluate, median, quantile, Heard, Outcome};

use crate::songs::Songs;
use crate::sounds::{Shrink, Sounds};
use crate::stage::{Stage, Turn, Voice};
use crate::wishes::{Board, Check, Group, Guest, Microphone, Singer, Wishes};

/// Enough for everybody at the largest party. Only some of them sing at once.
pub const MAX_PHONES: usize = 64;
/// The readings of a whole calibration have to fit, 100 a second.
const KEPT: usize = 2000;
/// A phone sends 50 times a second. This much silence means that its recording rests,
/// for example because the screen is locked.
const PAUSE_MS: f64 = 1000.0;
/// The network figures speak of the last ten seconds.
const RECENT_MS: f64 = 10_000.0;
/// A phone that is away for so long does not come back. Others keep their places and
/// wishes: most phones are locked between two songs.
const AWAY_MS: f64 = 60.0 * 60_000.0;
const MAX_NAME: usize = 20;
const MAX_DEVICE: usize = 200;
const MAX_ID: usize = 64;

/// What a phone sends.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromPhone {
    Hello {
        /// Chosen by the page, so that a phone gets its place back.
        id: String,
        name: String,
        device: String,
        /// What it is, for people: "iPhone".
        #[serde(default)]
        kind: String,
        /// Phones of one model are equally late.
        #[serde(default)]
        model: String,
    },
    /// Who sings into this phone: one of the names in [`Pong::people`].
    Person {
        name: String,
    },
    /// Sing a song with whoever wants to sing it as well, or not any more.
    Wish {
        song: String,
    },
    Withdraw {
        song: String,
    },
    /// Sing a song also if nobody else wants to, or rather wait.
    Alone {
        song: String,
        alone: bool,
    },
    /// What only the organizer may do.
    Organize {
        #[serde(flatten)]
        order: Order,
    },
    /// Sing into a microphone of the computer, or without one into the phone.
    Microphone {
        choice: Option<Microphone>,
    },
    /// The microphone is off. The next [`FromPhone::Voice`] turns it on.
    Rest,
    Ping {
        /// The newest [`Board`] that the phone has.
        #[serde(default)]
        seen: Option<u64>,
        sent: f64,
        round_trip: Option<f64>,
    },
    /// Time, pitch and level of each reading.
    Voice {
        #[serde(default)]
        echo: bool,
        epoch: Option<u32>,
        delay_ms: Option<f64>,
        readings: Vec<(f64, Option<f64>, f64)>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "order", rename_all = "snake_case")]
pub enum Order {
    /// Somebody without a phone.
    Add {
        name: String,
    },
    Remove {
        singer: String,
    },
    Assign {
        song: String,
        singers: Vec<String>,
    },
    /// More singers for a group or an open wish.
    Join {
        group: u64,
        singers: Vec<String>,
    },
    Give {
        singer: String,
        choice: Option<Microphone>,
    },
    /// The results of a singer belong to this profile, or only to the name.
    Profile {
        singer: String,
        profile: Option<String>,
    },
    Prefer {
        group: u64,
    },
    Dissolve {
        group: u64,
    },
    /// The first group goes on the stage, or the song of the one on the stage begins.
    Start,
    /// The group on the stage sings behind the next one.
    Later,
    /// The songs begin by themselves, or not any more.
    Automatic {
        on: bool,
    },
}

/// What the organizer wants from the game, see [`Room::wanted`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Start,
    Later,
    Automatic(bool),
}

/// The answer to a ping.
#[derive(Debug, Deserialize, Serialize)]
pub struct Pong {
    pub sent: f64,
    pub host: f64,
    pub place: usize,
    /// Start of the running calibration.
    pub calibration: Option<f64>,
    pub outcome: Option<serde_json::Value>,
    /// Everybody who sings in the game, and whose phone this is.
    #[serde(default)]
    pub people: Vec<String>,
    #[serde(default)]
    pub person: Option<String>,
    /// Who sings into this phone now. At the computer, somebody may have given it to
    /// another person, or another microphone to this one.
    #[serde(default)]
    pub singer: Option<String>,
    /// The microphone at the computer that this person was given there instead.
    #[serde(default)]
    pub instead: Option<String>,
    /// The own name, which got a number if somebody else had it before.
    #[serde(default)]
    pub name: String,
    /// This person sings now or next, in whatever mode.
    #[serde(default)]
    pub turn: Option<Turn>,
    /// All wishes, if the phone does not know them yet.
    #[serde(default)]
    pub board: Option<Board>,
}

/// What a phone says about itself.
#[derive(Clone, Copy, Default)]
pub struct Hello<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub device: &'a str,
    pub kind: &'a str,
    pub model: &'a str,
}

#[derive(Clone, Copy)]
struct Reading {
    heard: Heard,
    level_db: f64,
}

struct Phone {
    id: String,
    name: String,
    /// The name as this person has written it, without a number.
    signed: String,
    /// Whose results are sung here: the id of a profile. Only somebody at the computer or
    /// the organizer assigns it.
    profile: Option<String>,
    device: String,
    /// Which connection owns this place; `None` while the phone is away.
    connection: Option<u64>,
    /// When it connected, or left.
    entered_ms: f64,
    /// The same phone as a microphone of the game.
    input: Arc<RemoteInput>,
    /// May manage the singers and the queue. Only somebody at the computer allows it.
    organizer: bool,
    /// The microphone of the computer that this person takes instead of the phone.
    microphone: Option<Microphone>,
    /// Its microphone is on.
    sings: bool,
    /// It has been a microphone. It stays one for its person, also while it is off or
    /// away, until somebody at the computer removes it. A phone that only makes wishes is
    /// none.
    registered: bool,
    /// Known from an earlier evening and not seen since.
    absent: bool,
    /// Belongs to this evening, but was not seen since the game was started again.
    awaited: bool,
    /// Who chose this phone. Without a choice, the own name counts.
    person: Option<String>,
    readings: VecDeque<Reading>,
    round_trip_ms: Option<f64>,
    outcome: Option<Outcome>,
}

impl Phone {
    fn new(hello: &Hello, name: String, connection: u64, entered_ms: f64) -> Self {
        let kind = clean(hello.kind, MAX_NAME);
        // "Ada (iPhone)"
        let input_name = match kind.is_empty() {
            true => name.clone(),
            false => format!("{name} ({kind})"),
        };
        let model = clean(hello.model, MAX_NAME * 2);
        Phone {
            id: hello.id.to_string(),
            name,
            signed: clean(hello.name, MAX_NAME),
            profile: None,
            device: clean(hello.device, MAX_DEVICE),
            connection: Some(connection),
            entered_ms,
            input: Arc::new(RemoteInput::new(input_name, model)),
            sings: false,
            registered: false,
            absent: false,
            awaited: false,
            organizer: false,
            microphone: None,
            person: None,
            readings: VecDeque::new(),
            round_trip_ms: None,
            outcome: None,
        }
    }

    /// The place is free. The places of the others are numbers and must not move.
    fn vacant(&self) -> bool {
        self.id.is_empty()
    }

    /// It has not come yet, so another phone with its name may be the same one: a new
    /// address of the computer or another browser gives a phone a new id.
    fn unseen(&self) -> bool {
        self.absent || self.awaited
    }

    fn vacate(&mut self) {
        *self = Phone::new(&Hello::default(), String::new(), 0, 0.0);
        self.connection = None;
    }

    /// Connected, but nothing arrives.
    fn paused(&self, now_ms: f64) -> bool {
        let last = self.readings.back();
        let last_ms = last.map_or(0.0, |reading| reading.heard.arrived_ms);
        self.connection.is_some() && now_ms - last_ms.max(self.entered_ms) > PAUSE_MS
    }
}

/// The result as the pages read it.
fn for_pages(outcome: Outcome) -> serde_json::Value {
    match outcome {
        Outcome::Measured {
            delay_ms,
            spread_ms,
            arrival_ms,
            slowest_ms,
            tones,
        } => serde_json::json!({
            "result": "measured",
            "delay_ms": delay_ms,
            "spread_ms": spread_ms,
            "arrival_ms": arrival_ms,
            "slowest_ms": slowest_ms,
            "tones": tones,
        }),
        Outcome::TooQuiet { tones } => {
            serde_json::json!({ "result": "too_quiet", "tones": tones })
        }
        Outcome::Unsteady { spread_ms } => {
            serde_json::json!({ "result": "unsteady", "spread_ms": spread_ms })
        }
    }
}

#[derive(Default)]
struct Inside {
    /// The index is the place: number and color of the singer.
    phones: Vec<Phone>,
    connections: u64,
    calibration: Option<f64>,
    /// Everybody who sings in the game.
    people: Vec<String>,
    wishes: Wishes,
    songs: Arc<Songs>,
    /// How often the songs changed.
    songs_revision: u64,
    /// The microphones of the computer.
    microphones: Vec<Microphone>,
    /// What somebody at the computer gave to whom. It counts until the person or the
    /// organizer decides anew at a phone, and changes nothing else about the phones.
    given: Vec<(String, Microphone)>,
    check: Option<Vec<Check>>,
    /// Who sings now and next, as the game tells it.
    stage: Stage,
    /// The songs of this evening begin by themselves.
    automatic: bool,
    theme: String,
    /// Everything on the board that is no wish.
    others_revision: u64,
    /// People whom the organizer entered. They have no phone.
    singers: Vec<Entered>,
    entered: u64,
    /// The profiles of the statistics.
    profiles: Vec<Person>,
    /// What the organizer has asked for, until the game has read it.
    wanted: Vec<Wanted>,
    /// The game is in the mode for wishes.
    accepting: bool,
}

fn yes() -> bool {
    true
}

/// A phone that was a microphone or has a profile, as it is kept for the next start of the
/// game.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Known {
    id: String,
    name: String,
    device: String,
    input: String,
    model: String,
    person: Option<String>,
    microphone: Option<Microphone>,
    #[serde(default)]
    signed: String,
    #[serde(default)]
    profile: Option<String>,
    /// It was a microphone. Version 1.2 kept no others.
    #[serde(default = "yes")]
    registered: bool,
}

/// Everything about the phones that outlives the game.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Register {
    phones: Vec<Known>,
    given: Vec<(String, Microphone)>,
}

impl Register {
    /// Whether no phone was a microphone.
    pub fn is_empty(&self) -> bool {
        !self.phones.iter().any(|phone| phone.registered)
    }
}

struct Entered {
    guest: Guest,
    microphone: Option<Microphone>,
    profile: Option<String>,
}

impl Inside {
    /// Whoever was removed during a check does not come back with the others.
    fn forget_removed(&mut self) {
        let guests = self.wishes.queue().flat_map(|group| group.guests.iter());
        let gone = guests.filter(|guest| self.guest(&guest.id).is_none());
        let gone: Vec<_> = gone.map(|guest| guest.id.clone()).collect();
        for id in gone {
            self.wishes.forget(&id);
        }
    }

    fn everybody(&self) -> Vec<Singer> {
        let here = self.phones.iter().filter(|p| !p.vacant() && !p.absent);
        let phones = here.map(|phone| Singer {
            id: phone.id.clone(),
            name: phone.name.clone(),
            phone: true,
            here: phone.connection.is_some(),
            organizer: phone.organizer,
            microphone: phone.microphone.clone(),
            profile: self.profile(phone.profile.as_ref()),
        });
        let entered = self.singers.iter().map(|singer| Singer {
            id: singer.guest.id.clone(),
            name: singer.guest.name.clone(),
            phone: false,
            here: true,
            organizer: false,
            microphone: singer.microphone.clone(),
            profile: self.profile(singer.profile.as_ref()),
        });
        phones.chain(entered).collect()
    }

    /// A profile that still exists.
    fn profile(&self, id: Option<&String>) -> Option<Person> {
        let mut profiles = self.profiles.iter();
        profiles
            .find(|person| id.is_some() && person.id.as_ref() == id)
            .cloned()
    }

    /// The results of `singer` belong to `profile`, and to nobody else from now on.
    fn assign_profile(&mut self, singer: &str, profile: Option<String>) {
        let phones = self.phones.iter_mut().filter(|phone| !phone.vacant());
        let phones = phones.map(|phone| (phone.id.as_str(), &mut phone.profile));
        let entered = self.singers.iter_mut();
        let entered = entered.map(|s| (s.guest.id.as_str(), &mut s.profile));
        for (id, own) in phones.chain(entered) {
            if id == singer {
                own.clone_from(&profile);
            } else if *own == profile {
                *own = None;
            }
        }
        self.others_revision += 1;
    }

    fn guest(&self, id: &str) -> Option<Guest> {
        let entered = self.singers.iter().map(|singer| &singer.guest);
        let entered = entered.clone().find(|guest| guest.id == id).cloned();
        entered.or_else(|| {
            let phone = self.phones.iter().find(|phone| phone.id == id)?;
            let (id, name) = (phone.id.clone(), phone.name.clone());
            Some(Guest::new(id, name))
        })
    }

    fn obey(&mut self, order: Order) {
        self.others_revision += 1;
        match order {
            Order::Add { name } => {
                let name = clean(&name, MAX_NAME);
                if name.is_empty() || self.singers.len() >= MAX_PHONES {
                    return;
                }
                self.entered += 1;
                // No phone has such an id: theirs have no space.
                let id = format!("singer {}", self.entered);
                let name = self.own_name(&id, &name);
                self.singers.push(Entered {
                    guest: Guest::new(id, name),
                    microphone: None,
                    profile: None,
                });
            }
            Order::Remove { singer } => {
                self.wishes.forget(&singer);
                self.singers.retain(|entered| entered.guest.id != singer);
            }
            Order::Assign { song, singers } => {
                let guests = singers.iter().filter_map(|id| self.guest(id)).collect();
                if self.songs.has(&song) {
                    self.wishes.assign(&song, guests);
                }
            }
            Order::Join { group, singers } => {
                let guests = singers.iter().filter_map(|id| self.guest(id)).collect();
                self.wishes.join(group, guests);
            }
            Order::Give { singer, choice } => {
                if let Some(guest) = self.guest(&singer) {
                    self.given.retain(|(person, _)| *person != guest.name);
                }
                let entered = self.singers.iter_mut().find(|s| s.guest.id == singer);
                let phone = self.phones.iter_mut().find(|phone| phone.id == singer);
                if let Some(entered) = entered {
                    entered.microphone = choice;
                } else if let Some(phone) = phone {
                    if choice.is_none() {
                        // Whoever got this phone meanwhile gives it back.
                        let own = phone.input.name();
                        self.given.retain(|(_, input)| input.0 != own);
                    }
                    phone.microphone = choice;
                }
            }
            Order::Profile { singer, profile } => {
                if profile.is_none() || self.profile(profile.as_ref()).is_some() {
                    self.assign_profile(&singer, profile);
                }
            }
            Order::Prefer { group } => self.wishes.prefer(group),
            Order::Dissolve { group } => self.wishes.dissolve(group),
            Order::Start => self.wanted.push(Wanted::Start),
            Order::Later => self.wanted.push(Wanted::Later),
            Order::Automatic { on } => self.wanted.push(Wanted::Automatic(on)),
        }
    }

    /// Where somebody sings: into the chosen microphone, or into the phone.
    fn input(&self, phone: &Phone) -> Option<Microphone> {
        let chosen = phone.microphone.as_ref();
        let there = chosen.filter(|chosen| self.microphones.contains(chosen));
        let own = || (phone.input.name().to_string(), 0);
        there.cloned().or_else(|| phone.registered.then(own))
    }

    fn revision(&self) -> u64 {
        self.wishes.revision() + self.others_revision
    }

    fn board(&self, phone: &Phone) -> Board {
        Board {
            revision: self.revision(),
            microphones: self.microphones.clone(),
            microphone: phone.microphone.clone(),
            organizer: phone.organizer && self.accepting,
            accepting: self.accepting,
            check: self.check.clone(),
            automatic: self.automatic,
            theme: self.theme.clone(),
            singers: match phone.organizer {
                true => self.everybody(),
                false => Vec::new(),
            },
            profiles: match phone.organizer {
                true => self.profiles.clone(),
                false => Vec::new(),
            },
            ..self.wishes.board(&phone.id, self.songs_revision)
        }
    }

    /// The phone with this microphone, whether it is on or not.
    fn phone_of(&self, input: &Microphone) -> Option<&Phone> {
        let mut phones = self.phones.iter();
        phones.find(|phone| phone.registered && phone.input.name() == input.0)
    }

    fn remember_input(&mut self, person: &str, input: &Microphone) {
        let phone = self.phone_of(input).is_some();
        self.given
            .retain(|(other, taken)| other != person && !(phone && taken == input));
        self.given.push((person.to_string(), input.clone()));
        let surplus = self.given.len().saturating_sub(MAX_PHONES);
        self.given.drain(..surplus);
        self.others_revision += 1;
    }

    /// What a phone says counts more than what was given at the computer before.
    fn decide_anew(&mut self, place: usize) {
        let Some(phone) = self.phones.get(place) else {
            return;
        };
        let (person, own) = (self.person(phone).cloned(), phone.input.name().to_string());
        self.given
            .retain(|(other, input)| Some(other) != person.as_ref() && input.0 != own);
    }

    /// Everybody's microphone, as far as somebody chose one.
    fn chosen(&self) -> Vec<(String, Microphone)> {
        let there = |input: &Microphone| self.microphones.contains(input);
        let given = self.given.iter();
        let given = given.filter(|(person, input)| {
            self.people.contains(person)
                && (input.0.is_empty() || there(input) || self.phone_of(input).is_some())
        });
        let mut found: Vec<(String, Microphone)> = given.cloned().collect();
        let mut phones: Vec<_> = self.phones.iter().collect();
        phones.sort_by_key(|phone| (phone.connection.is_none(), phone.person.is_none()));
        for phone in phones {
            let (Some(person), Some(input)) = (self.person(phone), self.input(phone)) else {
                continue;
            };
            // Nobody else sings into a phone that was given away.
            let away = self.phone_of(&input).is_some();
            let mut known = found.iter();
            if !known.any(|(other, taken)| other == person || (away && *taken == input)) {
                found.push((person.clone(), input));
            }
        }
        for singer in &self.singers {
            let name = &singer.guest.name;
            let named = |person: &&String| person.to_lowercase() == name.to_lowercase();
            let person = self.people.iter().find(named);
            let input = singer.microphone.as_ref().filter(|input| there(input));
            if let (Some(person), Some(input)) = (person, input) {
                if !found.iter().any(|(known, _)| known == person) {
                    found.push((person.clone(), input.clone()));
                }
            }
        }
        found
    }

    /// The person who sings into a phone. At a party, everybody has a phone of their own,
    /// and what somebody chose before does not count.
    fn person(&self, phone: &Phone) -> Option<&String> {
        let chosen = phone.person.as_ref().filter(|_| !self.accepting);
        let named = |name: &String| {
            let mut people = self.people.iter();
            people.find(|person| person.to_lowercase() == name.trim().to_lowercase())
        };
        chosen.and_then(named).or_else(|| named(&phone.name))
    }

    fn voice(&self, person: &str) -> Voice {
        let mut chosen = self.chosen().into_iter();
        let chosen = chosen.find(|(other, _)| other == person);
        let chosen = chosen.map(|(_, input)| (self.phone_of(&input), input));
        let phone = match chosen {
            Some((None, input)) if input.0.is_empty() => return Voice::NoPhone,
            Some((None, input)) => return Voice::Wired(input),
            Some((phone, _)) => phone,
            None => None,
        };
        let own = |phone: &&Phone| {
            let known = !phone.vacant() && !phone.absent;
            known && self.person(phone).unwrap_or(&phone.name) == person
        };
        // Of several phones, one that is here.
        let gone = |phone: &&Phone| phone.connection.is_none();
        let phones = self.phones.iter().filter(own);
        match phone.or_else(|| phones.min_by_key(gone)) {
            None => Voice::NoPhone,
            Some(phone) if gone(&phone) => Voice::Away,
            Some(phone) if phone.sings => Voice::On,
            Some(_) => Voice::Off,
        }
    }

    fn remove(&mut self, place: usize) {
        let phone = &mut self.phones[place];
        let own = phone.input.name().to_string();
        self.wishes.forget(&phone.id);
        self.given.retain(|(_, input)| input.0 != own);
        phone.vacate();
        while self.phones.last().is_some_and(Phone::vacant) {
            self.phones.pop();
        }
        self.others_revision += 1;
    }

    /// The game knows exactly these phones as microphones.
    fn publish(&self) {
        let known = self.phones.iter().filter(|phone| phone.registered);
        mic::set_remote_inputs(known.map(|phone| phone.input.clone()).collect());
    }

    /// The name of the phone `id`, with a number if another phone has it.
    fn own_name(&self, id: &str, name: &str) -> String {
        let name = if name.is_empty() { "?" } else { name };
        let known = self.phones.iter().find(|phone| phone.id == id);
        // Nobody gets another name while the evening goes on, also if a better one is free
        // by now: the game may have this singer on the stage.
        let stays = known
            .filter(|phone| !phone.absent && phone.signed.to_lowercase() == name.to_lowercase());
        match stays {
            Some(phone) => phone.name.clone(),
            None => self.free_name(id, name),
        }
    }

    /// This name, or with a number if somebody else has it.
    fn free_name(&self, id: &str, name: &str) -> String {
        let known = self.phones.iter().any(|phone| phone.id == id);
        let taken = |wanted: &str| {
            // Who has not come yet gives way to a new phone, see [`Room::enter`], but not
            // to another one that is known.
            let phones = self.phones.iter();
            let phones = phones.filter(|phone| known || !phone.unseen());
            let phones = phones.map(|phone| (&phone.id, &phone.name));
            let entered = self.singers.iter().map(|s| (&s.guest.id, &s.guest.name));
            let mut others = phones.chain(entered).filter(|(other, _)| *other != id);
            others.any(|(_, name)| name.to_lowercase() == wanted.to_lowercase())
        };
        let numbered = (2..).map(|n| format!("{name} {n}"));
        let mut names = std::iter::once(name.to_string()).chain(numbered);
        names.find(|name| !taken(name)).unwrap_or_default()
    }

    /// Whether the evening needs this phone, also while it is locked for a long time.
    fn needed(&self, phone: &Phone) -> bool {
        phone.organizer || self.wishes.concern(&phone.id)
    }
}

pub struct Room {
    reference: Mutex<reference::Stream>,
    began: Instant,
    inside: Mutex<Inside>,
    /// Outside, so that nobody waits for a copy but who wants to listen.
    pub(crate) sounds: Sounds,
}

/// One phone for the page at the computer.
#[derive(Serialize)]
pub struct Shown {
    place: usize,
    name: String,
    device: String,
    connected: bool,
    /// The recording of the phone rests.
    paused: bool,
    pitch: Option<f64>,
    level_db: Option<f64>,
    /// From the middle of the sound behind a pitch to its arrival, without the
    /// delay of the recording: what detection and network add.
    transfer_ms: f64,
    transfer_95_ms: f64,
    transfer_max_ms: f64,
    round_trip_ms: Option<f64>,
    outcome: Option<serde_json::Value>,
    /// Time before now and pitch, for the curve.
    curve: Vec<(f64, Option<f64>)>,
}

#[derive(Serialize)]
pub struct State {
    phones: Vec<Shown>,
    calibrating: bool,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            began: Instant::now(),
            reference: Mutex::default(),
            inside: Mutex::default(),
            sounds: Sounds::default(),
        }
    }
}

impl Room {
    /// The clock of the computer, for everybody.
    pub fn now_ms(&self) -> f64 {
        self.began.elapsed().as_secs_f64() * 1000.0
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        // An error on the thread of one phone must not end the game.
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Give a phone its place back or a free one. `None` if the room is full.
    pub fn enter(&self, hello: Hello) -> Option<(usize, u64)> {
        let entered_ms = self.now_ms();
        let id = hello.id;
        // No page has such an id. An empty one would be a free place, and one with a space
        // could be that of somebody without a phone.
        if id.is_empty() || id.len() > MAX_ID || id.contains(char::is_whitespace) {
            return None;
        }
        let name = clean(hello.name, MAX_NAME);
        let mut guard = self.inside();
        let inside = &mut *guard;
        let name = inside.own_name(id, &name);
        inside.wishes.rename(id, &name);
        inside.connections += 1;
        let connection = inside.connections;
        let needed = inside.phones.iter().filter(|phone| inside.needed(phone));
        let needed: Vec<String> = needed.map(|phone| phone.id.clone()).collect();
        let phones = &mut inside.phones;
        let find = |wanted: &dyn Fn(&Phone) -> bool| phones.iter().position(wanted);
        let wanted = name.to_lowercase();
        let same_name = |phone: &Phone| {
            phone.unseen() && !wanted.is_empty() && phone.name.to_lowercase() == wanted
        };
        let free = |phone: &Phone| phone.connection.is_none() && !needed.contains(&phone.id);
        let place = find(&|phone| phone.id == id)
            .or_else(|| find(&same_name))
            .or_else(|| find(&Phone::vacant))
            .or_else(|| (phones.len() < MAX_PHONES).then_some(phones.len()))
            .or_else(|| find(&|phone| free(phone) && !phone.registered))
            .or_else(|| find(&|phone| phone.absent))
            .or_else(|| find(&free))?;
        let phone = Phone::new(&hello, name, connection, entered_ms);
        match phones.get_mut(place) {
            Some(known) if known.id == id || same_name(known) => {
                // The same phone keeps what was measured.
                let same = |a: &RemoteInput, b: &RemoteInput| {
                    (a.name(), a.model()) == (b.name(), b.model())
                };
                if !same(&known.input, &phone.input) {
                    for (_, input) in &mut inside.given {
                        if input.0 == known.input.name() {
                            input.0 = phone.input.name().to_string();
                        }
                    }
                    if !known.sings {
                        phone.input.rest();
                    }
                    known.input = phone.input;
                }
                // Somebody else has this phone now.
                if known.signed.to_lowercase() != phone.signed.to_lowercase() {
                    known.profile = None;
                }
                // Only somebody at the computer gives this role, and not to a name.
                known.organizer &= known.id == phone.id;
                known.signed = phone.signed;
                known.input.set_here(true);
                if known.id != phone.id {
                    inside.wishes.change_id(&known.id, &phone.id);
                    inside.wishes.rename(&phone.id, &phone.name);
                }
                known.id = phone.id;
                known.name = phone.name;
                (known.absent, known.awaited) = (false, false);
                known.device = phone.device;
                known.connection = phone.connection;
                known.entered_ms = phone.entered_ms;
            }
            Some(other) => {
                let gone = std::mem::replace(other, phone);
                let own = gone.input.name();
                inside.given.retain(|(_, input)| input.0 != own);
                inside.wishes.forget(&gone.id);
            }
            None => phones.push(phone),
        }
        inside.others_revision += 1;
        inside.publish();
        Some((place, connection))
    }

    pub fn leave(&self, place: usize, connection: u64) {
        let now = self.now_ms();
        let left = self.with(place, connection, |phone| {
            phone.connection = None;
            phone.entered_ms = now;
            phone.input.set_here(false);
            self.forget_delay(phone.input.name());
        });
        self.inside().others_revision += u64::from(left.is_some());
    }

    /// Everybody who sings in the game. The phones offer these names.
    pub fn set_people(&self, people: Vec<String>) {
        self.inside().people = people;
    }

    /// Per person with a phone the microphone that they use. Of several phones, the one
    /// that is here and was chosen counts.
    pub fn microphones(&self) -> Vec<(String, Microphone)> {
        self.inside().chosen()
    }

    /// Only actual phone microphones travel with a singer between seats.
    /// Older registrations and Open Mic can also name local device channels.
    pub fn phone_inputs(&self) -> Vec<(String, Microphone)> {
        let inside = self.inside();
        inside
            .chosen()
            .into_iter()
            .filter(|(_, input)| inside.phone_of(input).is_some())
            .collect()
    }

    /// Everybody at the party, for the screen.
    pub fn everybody(&self) -> Vec<Singer> {
        self.inside().everybody()
    }

    /// Somebody at the computer decides who may organize.
    pub fn toggle_organizer(&self, id: &str) {
        let mut inside = self.inside();
        if let Some(phone) = inside.phones.iter_mut().find(|phone| phone.id == id) {
            phone.organizer ^= true;
            inside.others_revision += 1;
        }
    }

    /// The profiles that a singer can get.
    pub fn set_profiles(&self, profiles: Vec<Person>) {
        let mut inside = self.inside();
        if inside.profiles != profiles {
            inside.profiles = profiles;
            inside.others_revision += 1;
        }
    }

    /// Somebody at the computer decides to whom the results of a singer belong: to a
    /// profile, or to the name. A phone keeps its profile until another name signs in.
    pub fn assign_profile(&self, singer: &str, profile: Option<String>) {
        self.inside().assign_profile(singer, profile);
    }

    pub fn organize(&self, place: usize, connection: u64, order: Order) -> bool {
        let allowed = self.with(place, connection, |phone| phone.organizer);
        let mut inside = self.inside();
        if allowed == Some(true) && inside.accepting {
            inside.obey(order);
        }
        allowed.is_some()
    }

    /// What the organizer has asked for since the last call.
    pub fn wanted(&self) -> Vec<Wanted> {
        std::mem::take(&mut self.inside().wanted)
    }

    /// Whether the songs begin by themselves, for the organizer.
    pub fn set_automatic(&self, automatic: bool) {
        let mut inside = self.inside();
        if inside.automatic != automatic {
            inside.automatic = automatic;
            inside.others_revision += 1;
        }
    }

    /// Who sings now and next. Every mode can tell it, and the phones of these people say
    /// so. The names are those of [`Room::set_people`].
    pub fn announce(&self, stage: Stage) {
        self.inside().stage = stage;
    }

    /// Everybody's wishes, as somebody without a part in them sees it.
    pub fn board(&self) -> Board {
        let inside = self.inside();
        inside.wishes.board("", inside.songs_revision)
    }

    /// The microphones of the computer, for people who do not want to sing into the phone.
    pub fn offer_microphones(&self, microphones: Vec<Microphone>) {
        let mut inside = self.inside();
        if inside.microphones != microphones {
            inside.microphones = microphones;
            inside.others_revision += 1;
        }
    }

    pub fn take_microphone(
        &self,
        place: usize,
        connection: u64,
        choice: Option<Microphone>,
    ) -> bool {
        let known = self.with(place, connection, |phone| phone.microphone = choice);
        if known.is_some() {
            let mut inside = self.inside();
            inside.decide_anew(place);
            inside.others_revision += 1;
        }
        known.is_some()
    }

    /// Somebody at the computer gave `person` a microphone. It may be a phone, also that
    /// of somebody else. Returns whether that concerns a phone. The phones stay on and
    /// keep their people, so that everything can be taken back.
    pub fn give(&self, person: &str, input: &Microphone) -> bool {
        let mut inside = self.inside();
        let chosen = inside.chosen();
        let mut known = chosen.iter();
        let phone = inside.phone_of(input).is_some();
        if !phone
            && !known
                .any(|(other, taken)| other == person || (!input.0.is_empty() && taken == input))
        {
            return false;
        }
        inside.remember_input(person, input);
        true
    }

    /// Return true if the choice was a phone. Choosing the seat's local input
    /// releases a phone without attaching the local channel to this singer.
    pub fn give_phone_or_use_seat(&self, person: &str, input: &Microphone) -> bool {
        let mut inside = self.inside();
        if inside.phone_of(input).is_some() {
            inside.remember_input(person, input);
            return true;
        }
        if matches!(inside.voice(person), Voice::On | Voice::Off | Voice::Away) {
            inside.remember_input(person, &Microphone::default());
        }
        false
    }

    /// The microphones before a song, `None` while nothing is checked.
    pub fn set_check(&self, check: Option<Vec<Check>>) {
        let mut inside = self.inside();
        if inside.check != check {
            inside.check = check;
            inside.others_revision += 1;
        }
    }

    /// The colors of the game.
    pub fn set_theme(&self, theme: &str) {
        let mut inside = self.inside();
        if inside.theme != theme {
            inside.theme = theme.to_string();
            inside.others_revision += 1;
        }
    }

    /// Somebody sings now: the radio belongs to the microphones.
    pub fn sings(&self) -> bool {
        let inside = self.inside();
        inside.wishes.on_stage() && inside.check.is_none()
    }

    pub fn theme(&self) -> String {
        self.inside().theme.clone()
    }

    /// Forget phones that left long ago. The others keep their places, which are numbers,
    /// so only the last ones go.
    pub fn tidy(&self) {
        let now = self.now_ms();
        let mut inside = self.inside();
        let gone = |phone: &Phone| {
            let away = phone.connection.is_none() && now - phone.entered_ms > AWAY_MS;
            away && !phone.registered && !phone.vacant()
        };
        for place in (0..inside.phones.len()).rev() {
            let concerns = |phone: &&Phone| gone(phone) && !phone.absent && !inside.needed(phone);
            if inside.phones.get(place).filter(concerns).is_none() {
                continue;
            }
            let phone = &mut inside.phones[place];
            if phone.profile.is_none() {
                inside.remove(place);
                continue;
            }
            // Its profile waits for the next evening.
            phone.absent = true;
            let id = phone.id.clone();
            inside.wishes.forget(&id);
            inside.others_revision += 1;
        }
    }

    /// Somebody at the computer removes a phone that is no microphone any more. It can
    /// come back like a new one.
    pub fn forget(&self, input: &str) {
        let mut inside = self.inside();
        let known = |phone: &Phone| phone.registered && phone.input.name() == input;
        if let Some(place) = inside.phones.iter().position(known) {
            inside.remove(place);
            inside.publish();
        }
    }

    /// What to keep for the next start.
    pub fn register(&self) -> Register {
        let inside = self.inside();
        let known = inside.phones.iter();
        let known = known.filter(|phone| phone.registered || phone.profile.is_some());
        let known = known.map(|phone| Known {
            id: phone.id.clone(),
            name: phone.name.clone(),
            device: phone.device.clone(),
            input: phone.input.name().to_string(),
            model: phone.input.model().to_string(),
            person: phone.person.clone(),
            microphone: phone.microphone.clone(),
            signed: phone.signed.clone(),
            profile: phone.profile.clone(),
            registered: phone.registered,
        });
        Register {
            phones: known.collect(),
            given: inside.given.clone(),
        }
    }

    /// The phones of the last time. They are not here yet, but keep their people.
    pub fn restore(&self, register: Register) {
        let mut inside = self.inside();
        for known in register.phones.into_iter().take(MAX_PHONES) {
            if known.id.is_empty() || inside.phones.iter().any(|phone| phone.id == known.id) {
                continue;
            }
            let hello = Hello {
                id: &known.id,
                device: &known.device,
                ..Default::default()
            };
            let mut phone = Phone::new(&hello, known.name, 0, 0.0);
            phone.connection = None;
            phone.input = Arc::new(RemoteInput::new(known.input, known.model));
            phone.input.set_here(false);
            phone.input.rest();
            phone.registered = known.registered;
            phone.absent = true;
            phone.signed = known.signed;
            phone.profile = known.profile;
            phone.person = known.person;
            phone.microphone = known.microphone;
            inside.phones.push(phone);
        }
        inside.given = register.given;
        inside.publish();
    }

    /// The songs that the phones offer. Wishes for songs that are gone go as well.
    pub fn set_songs(&self, songs: Songs) {
        let mut inside = self.inside();
        inside.wishes.keep_songs(|song| songs.has(song));
        inside.songs = Arc::new(songs);
        // A page may stay open while the game starts again. So the number says when, and no
        // two starts have the same one.
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |now| now.as_millis() as u64);
        inside.songs_revision = now.max(inside.songs_revision + 1);
    }

    /// What makes a small copy of a song that is too large for a phone.
    pub fn set_shrink(&self, shrink: Shrink) {
        self.sounds.set(shrink);
    }

    /// Whether guests can wish for songs now.
    pub fn accept(&self, accepting: bool) {
        let mut inside = self.inside();
        if inside.accepting != accepting {
            inside.accepting = accepting;
            inside.others_revision += 1;
        }
    }

    pub fn songs(&self) -> Arc<Songs> {
        self.inside().songs.clone()
    }

    pub fn wish(&self, place: usize, connection: u64, song: &str) -> bool {
        let guest = self.with(place, connection, |phone| {
            Guest::new(phone.id.clone(), phone.name.clone())
        });
        let Some(guest) = guest else {
            return false;
        };
        let mut inside = self.inside();
        if inside.accepting && inside.songs.has(song) {
            inside.wishes.wish(song, guest);
        }
        true
    }

    pub fn withdraw(&self, place: usize, connection: u64, song: &str) -> bool {
        let id = self.with(place, connection, |phone| phone.id.clone());
        if let Some(id) = &id {
            self.inside().wishes.withdraw(song, id);
        }
        id.is_some()
    }

    pub fn alone(&self, place: usize, connection: u64, song: &str, alone: bool) -> bool {
        let id = self.with(place, connection, |phone| phone.id.clone());
        if let Some(id) = &id {
            self.inside().wishes.alone(song, id, alone);
        }
        id.is_some()
    }

    /// The groups that wait for the stage.
    pub fn queue(&self) -> Vec<Group> {
        self.inside().wishes.queue().cloned().collect()
    }

    /// The next group, which is on the stage from now on.
    pub fn take_group(&self) -> Option<Group> {
        self.inside().wishes.take_first()
    }

    /// The group on the stage goes back to the head of the queue.
    pub fn return_group(&self) {
        let mut inside = self.inside();
        inside.wishes.take_back();
        inside.forget_removed();
    }

    /// The next group is on the stage from now on, and the one that was there comes after
    /// it. `None` if nobody else waits: then everything stays.
    pub fn later(&self) -> Option<Group> {
        let mut inside = self.inside();
        let next = inside.wishes.later();
        inside.forget_removed();
        next
    }

    pub fn dissolve_group(&self, id: u64) {
        self.inside().wishes.dissolve(id);
    }

    /// What `person` would sing into now, for the pages before a round. Somebody whose phone
    /// is off or away has nothing until another microphone is chosen.
    pub fn voice(&self, person: &str) -> Voice {
        self.inside().voice(person)
    }

    pub fn leave_stage(&self) {
        self.inside().wishes.leave_stage();
    }

    /// The group on the stage has sung to the end.
    pub fn count_songs(&self) {
        self.inside().wishes.count();
    }

    /// The evening begins again: no song was sung yet.
    pub fn start_over(&self) {
        self.inside().wishes.start_over();
    }

    /// The microphone of a phone is off. It stays the one of its person.
    pub fn rest(&self, place: usize, connection: u64) -> bool {
        let known = self.with(place, connection, |phone| {
            phone.sings = false;
            phone.input.rest();
            self.forget_delay(phone.input.name());
        });
        known.is_some()
    }

    /// Whether anybody is here.
    pub fn connected(&self) -> usize {
        let inside = self.inside();
        inside
            .phones
            .iter()
            .filter(|p| p.connection.is_some())
            .count()
    }

    /// Somebody chose a name at a phone. Whoever had this person before has nobody now.
    pub fn choose(&self, place: usize, connection: u64, name: String) -> bool {
        let chosen = self.with(place, connection, |phone| phone.person = Some(name.clone()));
        if chosen.is_some() {
            let mut inside = self.inside();
            for (other, phone) in inside.phones.iter_mut().enumerate() {
                if other != place && phone.person.as_ref() == Some(&name) {
                    phone.person = None;
                }
            }
            inside.decide_anew(place);
        }
        chosen.is_some()
    }

    /// Reaches the phone only if this connection still owns the place.
    fn with<T>(
        &self,
        place: usize,
        connection: u64,
        act: impl FnOnce(&mut Phone) -> T,
    ) -> Option<T> {
        let mut inside = self.inside();
        let phone = inside.phones.get_mut(place)?;
        (phone.connection == Some(connection)).then(|| act(phone))
    }

    pub fn hear(
        &self,
        place: usize,
        connection: u64,
        readings: &[(f64, Option<f64>, f64)],
    ) -> bool {
        let arrived_ms = self.now_ms();
        let shift_ms = mic::clock_ms() - arrived_ms;
        let begins = self.with(place, connection, |phone| {
            phone.sings = true;
            let begins = !std::mem::replace(&mut phone.registered, true);
            phone
                .input
                .hear(readings.iter().map(|&(time_ms, pitch, level_db)| {
                    let recorded_ms = time_ms + shift_ms;
                    RemotePitch {
                        recorded_ms,
                        pitch,
                        level_db,
                    }
                }));
            for &(time_ms, pitch, level_db) in readings {
                let heard = Heard {
                    time_ms,
                    arrived_ms,
                    pitch,
                };
                phone.readings.push_back(Reading { heard, level_db });
            }
            let surplus = phone.readings.len().saturating_sub(KEPT);
            phone.readings.drain(..surplus);
            begins
        });
        if begins == Some(true) {
            self.inside().publish();
        }
        begins.is_some()
    }

    /// `None` once another connection has taken over the place.
    pub fn answer(
        &self,
        place: usize,
        connection: u64,
        sent: f64,
        round_trip: Option<f64>,
        seen: Option<u64>,
    ) -> Option<Pong> {
        let outcome = self.with(place, connection, |phone| {
            phone.round_trip_ms = round_trip;
            phone.outcome
        })?;
        let inside = self.inside();
        let phone = inside.phones.get(place)?;
        let person = inside.person(phone);
        let chosen = inside.chosen();
        let own = |(_, input): &&(String, Microphone)| input.0 == phone.input.name();
        let singer = chosen.iter().find(own).map(|(singer, _)| singer.clone());
        let given = inside.given.iter().find(|(other, _)| Some(other) == person);
        let given = given.filter(|given| chosen.contains(given) && !own(given));
        let news = seen != Some(inside.revision());
        let board = || inside.board(phone);
        // At a party, everybody has an own phone or was entered by the organizer.
        let people = match inside.accepting {
            true if inside.singers.is_empty() => Vec::new(),
            true => {
                let entered = inside.singers.iter().map(|s| s.guest.name.clone());
                std::iter::once(phone.name.clone()).chain(entered).collect()
            }
            false => inside.people.clone(),
        };
        Some(Pong {
            name: phone.name.clone(),
            board: news.then(board),
            people,
            turn: inside.stage.turn(person.unwrap_or(&phone.name)),
            person: person.cloned(),
            singer,
            instead: given.map(|(_, input)| input.0.clone()),
            sent,
            host: self.now_ms(),
            place,
            calibration: inside.calibration,
            outcome: outcome.map(for_pages),
        })
    }

    /// Tell the phones when the song time of the tones was 0; `None` at the end.
    pub fn set_calibration(&self, began_ms: Option<f64>) {
        self.inside().calibration = began_ms;
    }

    /// Judge what the phones heard. Returns name, device and result of each one, `None`
    /// for a phone whose recording rests.
    pub fn evaluate(&self, began_ms: f64) -> Vec<(String, String, Option<Outcome>)> {
        let now = self.now_ms();
        let mut inside = self.inside();
        let here = inside.phones.iter_mut().filter(|p| p.connection.is_some());
        here.map(|phone| {
            let heard: Vec<_> = phone.readings.iter().map(|r| r.heard).collect();
            phone.outcome = (!phone.paused(now)).then(|| evaluate(&heard, began_ms));
            (phone.name.clone(), phone.device.clone(), phone.outcome)
        })
        .collect()
    }

    /// Everything that the page at the computer shows, with `curve_ms` of the voice.
    pub fn state(&self, curve_ms: f64) -> State {
        let now = self.now_ms();
        let inside = self.inside();
        let show = |(place, phone): (usize, &Phone)| {
            let recent = || {
                let recent = phone.readings.iter().rev();
                recent.take_while(|r| now - r.heard.arrived_ms < RECENT_MS)
            };
            let transfer = || recent().map(|r| r.heard.arrived_ms - r.heard.time_ms);
            let newest = recent().next().filter(|r| now - r.heard.arrived_ms < 500.0);
            let curve = recent().take_while(|r| now - r.heard.time_ms < curve_ms);
            Shown {
                place,
                name: phone.name.clone(),
                device: phone.device.clone(),
                connected: phone.connection.is_some(),
                paused: phone.paused(now),
                pitch: newest.and_then(|r| r.heard.pitch),
                level_db: newest.map(|r| r.level_db),
                transfer_ms: median(transfer()),
                transfer_95_ms: quantile(transfer(), 0.95),
                transfer_max_ms: quantile(transfer(), 1.0),
                round_trip_ms: phone.round_trip_ms,
                outcome: phone.outcome.map(for_pages),
                curve: curve
                    .map(|r| (now - r.heard.time_ms, r.heard.pitch))
                    .collect(),
            }
        };
        let known = inside.phones.iter().enumerate();
        let known = known.filter(|(_, phone)| !phone.vacant() && !phone.absent);
        State {
            phones: known.map(show).collect(),
            calibrating: inside.calibration.is_some(),
        }
    }
}

/// Text from a phone on one line, without anything invisible.
fn clean(text: &str, longest: usize) -> String {
    let visible = text.chars().filter(|c| !c.is_control());
    visible.take(longest).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn hello<'a>(id: &'a str, name: &'a str) -> Hello<'a> {
        Hello {
            id,
            name,
            kind: "iPhone",
            model: "iPhone 393x852",
            ..Default::default()
        }
    }

    #[test]
    fn a_phone_belongs_to_the_person_of_its_name_until_another_one_is_chosen() {
        let room = Room::default();
        room.set_people(["Ada", "Bob", "Cleo"].map(String::from).to_vec());
        let (ada, connection) = room.enter(hello("a", " ada ")).unwrap();
        let (guest, other) = room.enter(hello("b", "")).unwrap();
        let mics = |room: &Room| {
            let mut mics = room.microphones();
            mics.sort();
            mics.into_iter()
                .map(|(person, (mic, _))| format!("{person}: {mic}"))
                .collect::<Vec<_>>()
        };
        assert!(mics(&room).is_empty(), "a phone without a microphone");
        room.hear(ada, connection, &[]);
        room.hear(guest, other, &[]);
        assert_eq!(mics(&room), ["Ada: ada (iPhone)"]);
        assert!(room.choose(guest, other, "Bob".into()));
        assert_eq!(mics(&room), ["Ada: ada (iPhone)", "Bob: ? (iPhone)"]);
        assert_eq!(
            room.answer(guest, other, 0.0, None, None)
                .unwrap()
                .person
                .as_deref(),
            Some("Bob")
        );
        // The one phone goes from hand to hand.
        assert!(room.choose(ada, connection, "Bob".into()));
        assert_eq!(mics(&room), ["Bob: ada (iPhone)"]);
        // Off, but still the one of the same person.
        room.rest(ada, connection);
        assert_eq!(mics(&room), ["Bob: ada (iPhone)"]);
        // A stranger's name means nobody, and a phone that left gives way.
        room.set_people(vec!["Dora".into()]);
        assert!(mics(&room).is_empty());
        assert!(!room.choose(ada, connection + 9, "Dora".into()));
    }

    #[test]
    fn releasing_a_channel_does_not_reactivate_the_phone() {
        let room = Room::default();
        room.set_people(vec!["Ada".into()]);
        let left = ("USB".into(), 0);
        room.offer_microphones(vec![left.clone()]);
        let (ada, connection) = room.enter(hello("a", "Ada")).unwrap();
        room.hear(ada, connection, &[]);
        assert!(room.give("Ada", &left));
        assert!(room.give("Ada", &Microphone::default()));
        assert_eq!(room.microphones(), [("Ada".into(), Microphone::default())]);
        assert_eq!(room.voice("Ada"), Voice::NoPhone);
        assert!(room.give("Ada", &left));
        assert_eq!(room.voice("Ada"), Voice::Wired(left));
    }

    #[test]
    fn who_does_not_want_to_sing_into_the_phone_takes_another_microphone() {
        let room = Room::default();
        room.set_people(["Ada", "Bob"].map(String::from).to_vec());
        let wired = |channel| ("Karaoke".to_string(), channel);
        room.offer_microphones(vec![wired(0), wired(1)]);
        let (ada, one) = room.enter(hello("a", "Ada")).unwrap();
        let (bob, two) = room.enter(hello("b", "Bob")).unwrap();
        // No microphone of the phone is needed for that.
        assert!(room.take_microphone(ada, one, Some(wired(1))));
        room.hear(bob, two, &[]);
        let ada_has = |input| ("Ada".to_string(), input);
        let bob_has = |input| ("Bob".to_string(), input);
        let phone = |name: &str| (name.to_string(), 0);
        let phones = [ada_has(wired(1)), bob_has(phone("Bob (iPhone)"))];
        assert_eq!(room.microphones(), phones);
        // Unplugged: the phone is what remains.
        room.offer_microphones(vec![wired(0)]);
        room.hear(ada, one, &[]);
        assert_eq!(room.microphones()[0], ada_has(phone("Ada (iPhone)")));
        // The same at the computer, also with the phone of somebody else.
        assert_eq!(
            ["Ada", "Bob"].map(|name| room.voice(name)),
            [Voice::On, Voice::On]
        );
        room.rest(ada, one);
        assert_eq!(room.voice("Ada"), Voice::Off, "hers is off");
        room.hear(ada, one, &[]);
        assert!(room.give("Bob", &wired(0)));
        assert!(room.microphones().contains(&bob_has(wired(0))));
        // The phone stays on and in the list, and says what happened.
        let bobs = |room: &Room| {
            let pong = room.answer(bob, two, 0.0, None, None).unwrap();
            (pong.person, pong.singer, pong.instead)
        };
        let named = |name: &str| Some(name.to_string());
        assert_eq!(bobs(&room), (named("Bob"), None, named("Karaoke")));
        assert!(room.inside().phones[bob].sings);
        assert!(room.give("Bob", &phone("Bob (iPhone)")));
        assert_eq!(bobs(&room), (named("Bob"), named("Bob"), None));
        assert!(room.give("Ada", &phone("Bob (iPhone)")), "for one song");
        assert_eq!(bobs(&room), (named("Bob"), named("Ada"), None));
        assert!(room.take_microphone(bob, two, None), "Bob takes it back");
        assert_eq!(bobs(&room), (named("Bob"), named("Bob"), None));
        assert!(room.give("Bob", &phone("Ada (iPhone)")));
        assert_eq!(room.microphones(), [bob_has(phone("Ada (iPhone)"))]);
        assert!(!room.give("Cleo", &wired(0)), "she has no phone");
    }

    #[test]
    fn the_pages_before_a_round_know_what_everybody_sings_into() {
        let room = Room::default();
        room.set_people(["Ada", "Bob", "Cleo"].map(String::from).to_vec());
        let wired = ("Karaoke".to_string(), 0);
        room.offer_microphones(vec![wired.clone()]);
        let (ada, one) = room.enter(hello("a", "Ada")).unwrap();
        let voices = || ["Ada", "Bob", "Cleo"].map(|name| room.voice(name));
        let nobody = Voice::NoPhone;
        assert_eq!(voices(), [Voice::Off, nobody.clone(), nobody.clone()]);
        room.hear(ada, one, &[]);
        assert_eq!(voices(), [Voice::On, nobody.clone(), nobody.clone()]);
        // In a contest somebody else can sing into a phone.
        room.choose(ada, one, "Bob".into());
        assert_eq!(voices(), [nobody.clone(), Voice::On, nobody.clone()]);
        room.leave(ada, one);
        assert_eq!(voices(), [nobody.clone(), Voice::Away, nobody.clone()]);
        assert!(room.give("Bob", &wired));
        assert_eq!(voices(), [nobody.clone(), Voice::Wired(wired), nobody]);
    }

    #[test]
    fn the_phones_of_whoever_sings_now_and_next_say_so_in_every_mode() {
        use crate::stage::Act;
        let room = Room::default();
        room.set_people(["Ada", "Bob"].map(String::from).to_vec());
        let ada = room.enter(hello("a", " ada")).unwrap();
        let guest = room.enter(hello("b", "Somebody")).unwrap();
        let act = |name: &str| Act {
            names: vec![name.into()],
            song: "One".into(),
            begins_in: Some(7.5),
        };
        room.announce(Stage {
            mode: "Teams".into(),
            now: Some(act("Ada")),
            next: Some(act("Bob")),
        });
        let turn = |(place, connection)| {
            let pong = room.answer(place, connection, 0.0, None, None);
            let turn = pong.unwrap().turn;
            turn.map(|turn| (turn.mode, turn.now, turn.begins_in))
        };
        assert_eq!(turn(ada), Some(("Teams".into(), true, Some(7.5))));
        assert_eq!(turn(guest), None);
        room.choose(guest.0, guest.1, "Bob".into());
        assert_eq!(turn(guest), Some(("Teams".into(), false, Some(7.5))));
        room.announce(Stage::default());
        assert_eq!(turn(ada), None);
    }

    #[test]
    fn only_the_organizer_enters_singers_and_assigns_songs() {
        let room = Room::default();
        let x = crate::songs::Song {
            id: "x".into(),
            title: "x".into(),
            ..Default::default()
        };
        room.set_songs(Songs::new(vec![x], Default::default()));
        room.offer_microphones(vec![("USB".into(), 0)]);
        room.accept(true);
        let (place, connection) = room.enter(hello("a", "Ada")).unwrap();
        let send = |order: &str| {
            let message = format!(r#"{{"type":"organize",{order}}}"#);
            let Ok(FromPhone::Organize { order }) = serde_json::from_str(&message) else {
                panic!("{message}");
            };
            room.organize(place, connection, order)
        };
        assert!(send(r#""order":"add","name":"Opa""#) && send(r#""order":"start""#));
        assert_eq!(room.everybody().len(), 1, "a guest may not do that");
        assert!(room.wanted().is_empty());
        let board = || {
            room.answer(place, connection, 0.0, None, None)
                .unwrap()
                .board
                .unwrap()
        };
        assert!(board().singers.is_empty() && !board().organizer);

        room.toggle_organizer("a");
        for name in ["Opa", "ada"] {
            send(&format!(r#""order":"add","name":"{name}""#));
        }
        let names: Vec<_> = board()
            .singers
            .into_iter()
            .map(|s| (s.name, s.phone))
            .collect();
        let expected = [("Ada", true), ("Opa", false), ("ada 2", false)];
        assert_eq!(
            names,
            expected.map(|(name, phone)| (name.to_string(), phone))
        );
        let opa = board().singers[1].id.clone();
        send(&format!(
            r#""order":"assign","song":"x","singers":["{opa}","a","nobody"]"#
        ));
        send(&format!(
            r#""order":"give","singer":"{opa}","choice":["USB",0]"#
        ));
        assert_eq!(room.queue()[0].names(), ["Opa", "Ada"]);
        room.set_people(vec!["Opa".into(), "Ada".into()]);
        assert_eq!(
            room.microphones(),
            [("Opa".to_string(), ("USB".to_string(), 0))]
        );
        send(r#""order":"add","name":"Oma""#);
        let (oma, group) = (board().singers[3].id.clone(), room.queue()[0].id);
        send(&format!(
            r#""order":"join","group":{group},"singers":["{oma}","{opa}","nobody"]"#
        ));
        assert_eq!(room.queue()[0].names(), ["Opa", "Ada", "Oma"]);
        send(&format!(r#""order":"remove","singer":"{oma}""#));
        send(r#""order":"start""#);
        assert_eq!(room.wanted(), [Wanted::Start]);
        assert!(room.wanted().is_empty(), "asked for once");
        send(r#""order":"automatic","on":true"#);
        send(r#""order":"later""#);
        assert_eq!(room.wanted(), [Wanted::Automatic(true), Wanted::Later]);
        send(&format!(r#""order":"remove","singer":"{opa}""#));
        assert_eq!(room.everybody().len(), 2);
        assert_eq!(room.board().open[0].names, ["Ada"]);
    }

    #[test]
    fn a_phone_keeps_its_profile_until_another_name_signs_in() {
        let person = |id: &str, name: &str| Person {
            id: Some(id.into()),
            name: name.into(),
        };
        let profiles = || vec![person("1", "Alexander"), person("2", "Bob")];
        let of = |room: &Room, id: &str| {
            let everybody = room.everybody();
            let singer = everybody.into_iter().find(|singer| singer.id == id);
            singer.unwrap().profile.map(|profile| profile.name)
        };
        let mut room = Room::default();
        room.set_profiles(profiles());
        room.accept(true);
        let (place, connection) = room.enter(hello("a", "Alex")).unwrap();
        let other = room.enter(hello("b", "Alex")).unwrap();
        let send = |order: &str| {
            let order: Order = serde_json::from_str(order).unwrap();
            room.organize(place, connection, order);
        };
        let give = r#"{"order":"profile","singer":"b","profile":"1"}"#;
        send(give);
        assert_eq!(of(&room, "b"), None, "a guest may not do that");
        let board = || room.answer(place, connection, 0.0, None, None);
        let board = || board().unwrap().board.unwrap();
        assert!(board().profiles.is_empty());
        room.toggle_organizer("a");
        assert_eq!(board().profiles, profiles());
        send(give);
        send(r#"{"order":"add","name":"Opa"}"#);
        send(r#"{"order":"profile","singer":"singer 1","profile":"2"}"#);
        send(r#"{"order":"profile","singer":"b","profile":"nobody"}"#);
        assert_eq!(of(&room, "b").as_deref(), Some("Alexander"));
        assert_eq!(of(&room, "singer 1").as_deref(), Some("Bob"));
        // A profile belongs to one of them.
        room.assign_profile("a", Some("1".into()));
        assert_eq!(
            (of(&room, "a"), of(&room, "b")),
            (Some("Alexander".into()), None)
        );
        room.assign_profile("b", Some("1".into()));

        // The phone was no microphone, but its profile stays, also for the next start.
        room.leave(other.0, other.1);
        room.began -= std::time::Duration::from_secs(3601);
        room.tidy();
        assert_eq!(room.everybody().len(), 2, "it has left");
        let kept = serde_json::to_string(&room.register()).unwrap();
        let kept: Register = serde_json::from_str(&kept).unwrap();
        assert!(kept.is_empty(), "no microphone");
        let again = Room::default();
        again.set_profiles(profiles());
        again.restore(kept.clone());
        assert!(again.everybody().is_empty());
        again.enter(hello("b", "Alex")).unwrap();
        assert_eq!(of(&again, "b").as_deref(), Some("Alexander"));
        // The profile was deleted.
        again.set_profiles(vec![person("2", "Bob")]);
        assert_eq!(of(&again, "b"), None);
        let lent = Room::default();
        lent.set_profiles(profiles());
        lent.restore(kept);
        lent.enter(hello("b", "Kim")).unwrap();
        assert_eq!(of(&lent, "b"), None, "somebody else has the phone now");
    }

    #[test]
    fn a_phone_learns_of_wishes_only_when_they_change() {
        let room = Room::default();
        let song = |id: &str| crate::songs::Song {
            id: id.into(),
            title: id.into(),
            ..Default::default()
        };
        room.set_songs(Songs::new(vec![song("x"), song("y")], Default::default()));
        room.accept(true);
        let (ada, one) = room.enter(hello("a", "Ada")).unwrap();
        let (bob, two) = room.enter(hello("b", "Bob")).unwrap();
        assert!(room.wish(ada, one, "x") && room.wish(ada, one, "no such song"));
        let board = |seen| room.answer(bob, two, 0.0, None, seen).unwrap().board;
        let first = board(None).unwrap();
        assert_eq!(first.open.len(), 1);
        assert_eq!(
            (first.open[0].names[0].as_str(), first.open[0].mine),
            ("Ada", false)
        );
        assert!(board(Some(first.revision)).is_none());
        room.wish(bob, two, "x");
        let pair = board(Some(first.revision)).unwrap();
        assert!(pair.open.is_empty() && pair.queue[0].mine);
        // The song disappears from the library.
        room.set_songs(Songs::new(vec![song("y")], Default::default()));
        assert!(room.take_group().is_none());
        assert_eq!(board(Some(pair.revision)).unwrap().songs, first.songs + 1);
    }

    #[test]
    fn two_phones_with_one_name_stay_apart_and_old_ones_are_forgotten() {
        let mut room = Room::default();
        let phones = ["a", "b"].map(|id| room.enter(hello(id, "Ada")).unwrap());
        let names = |room: &Room| {
            let inside = room.inside();
            let names = inside.phones.iter().map(|p| p.input.name().to_string());
            names.collect::<Vec<_>>()
        };
        assert_eq!(names(&room), ["Ada (iPhone)", "Ada 2 (iPhone)"]);
        // Loading the page again changes nothing.
        let again = room.enter(hello("a", "Ada")).unwrap();
        assert_eq!(names(&room), ["Ada (iPhone)", "Ada 2 (iPhone)"]);
        room.leave(phones[1].0, phones[1].1);
        room.tidy();
        assert_eq!(names(&room).len(), 2, "it may come back");
        room.began -= std::time::Duration::from_secs(3601);
        room.tidy();
        assert_eq!(names(&room), ["Ada (iPhone)"]);
        assert_eq!(room.connected(), 1);
        room.leave(again.0, again.1);
    }

    #[test]
    fn a_registered_phone_keeps_its_person_until_somebody_removes_it() {
        let ada_has = |input: &str| ("Ada".to_string(), (input.to_string(), 0));
        let mut room = Room::default();
        room.set_people(["Ada", "Bob"].map(String::from).to_vec());
        let (ada, one) = room.enter(hello("a", "Ada")).unwrap();
        let (guest, two) = room.enter(hello("g", "Guest")).unwrap();
        assert!(room.register().is_empty(), "nobody has sung");
        room.hear(ada, one, &[]);
        room.leave(ada, one);
        room.leave(guest, two);
        assert_eq!(room.microphones(), [ada_has("Ada (iPhone)")]);
        // Hours later, only the phone without a microphone is forgotten.
        room.began -= std::time::Duration::from_secs(9000);
        room.tidy();
        assert_eq!(room.everybody().len(), 1);
        assert_eq!(room.microphones(), [ada_has("Ada (iPhone)")]);

        // The game starts again: the phone is known but no guest yet.
        let saved = serde_json::to_string(&room.register()).unwrap();
        let next = || {
            let room = Room::default();
            room.set_people(["Ada", "Bob"].map(String::from).to_vec());
            room.restore(serde_json::from_str(&saved).unwrap());
            room
        };
        let room = next();
        assert!(room.everybody().is_empty() && room.connected() == 0);
        assert_eq!(room.microphones(), [ada_has("Ada (iPhone)")]);
        let input = |room: &Room| room.inside().phones[0].input.clone();
        assert_eq!(input(&room).state(), mic::MicState::Away);
        assert_eq!(input(&room).model(), "iPhone 393x852");
        let (ada, one) = room.enter(hello("a", "Ada")).unwrap();
        assert_eq!(input(&room).state(), mic::MicState::Off);
        room.hear(ada, one, &[]);
        assert_eq!(input(&room).state(), mic::MicState::Works);
        assert_eq!(room.voice("Ada"), Voice::On);

        // Another browser of the same person takes the place of the old one.
        let room = next();
        assert!(room.give("Bob", &("Ada (iPhone)".to_string(), 0)));
        let android = Hello {
            kind: "Android",
            ..hello("new", "ada")
        };
        room.enter(android).unwrap();
        assert_eq!(room.everybody().len(), 1);
        let bob = ("Bob".to_string(), ("ada (Android)".to_string(), 0));
        assert_eq!(room.microphones(), [bob]);

        let (bob, two) = room.enter(hello("b", "Bob")).unwrap();
        room.forget("ada (Android)");
        assert!(room.microphones().is_empty() && room.register().is_empty());
        assert!(room.hear(bob, two, &[]), "the others keep their places");
        assert_eq!(room.enter(hello("c", "Cleo")).unwrap().0, 0);
    }

    #[test]
    fn a_phone_gets_its_place_back_and_the_old_connection_loses_it() {
        let room = Room::default();
        let (first, old) = room.enter(hello("a", "Ada")).unwrap();
        let (second, _) = room.enter(hello("b", "Bob")).unwrap();
        assert_eq!((first, second), (0, 1));
        assert!(room.hear(first, old, &[(1.0, Some(9.0), -20.0)]));

        let (again, new) = room.enter(hello("a", "Ada\n")).unwrap();
        assert_eq!(again, first);
        assert!(!room.hear(first, old, &[(2.0, None, -20.0)]));
        // The late end of the old connection does not send the phone away.
        room.leave(first, old);
        assert!(room.answer(first, new, 5.0, Some(4.0), None).is_some());
        let state = room.state(1000.0);
        assert!(state.phones[0].connected);
        assert_eq!(state.phones[0].name, "Ada");
        assert_eq!(state.phones[0].curve.len(), 1);
    }

    #[test]
    fn a_full_room_gives_away_only_places_of_phones_that_left() {
        let room = Room::default();
        let phones: Vec<_> = (0..MAX_PHONES)
            .map(|phone| room.enter(hello(&phone.to_string(), "")).unwrap())
            .collect();
        assert!(room.enter(hello("late", "")).is_none());
        let (place, connection) = phones[2];
        room.leave(place, connection);
        assert_eq!(room.enter(hello("late", "")).unwrap().0, place);
    }

    #[test]
    fn keeps_a_bounded_number_of_readings() {
        let room = Room::default();
        let (place, connection) = room.enter(hello("a", "")).unwrap();
        for _ in 0..30 {
            room.hear(place, connection, &[(0.0, None, -90.0); 100]);
        }
        assert_eq!(room.inside().phones[0].readings.len(), KEPT);
    }

    #[test]
    fn a_phone_in_standby_is_paused_and_not_judged() {
        let mut room = Room::default();
        let (place, connection) = room.enter(hello("a", "Ada")).unwrap();
        // It has just come and is still preparing.
        assert!(!room.state(0.0).phones[0].paused);
        room.began -= std::time::Duration::from_secs(5);
        assert!(room.state(0.0).phones[0].paused);
        assert_eq!(room.evaluate(0.0)[0].2, None);
        room.hear(place, connection, &[(0.0, None, -90.0)]);
        assert!(!room.state(0.0).phones[0].paused);
        assert_eq!(
            room.evaluate(0.0)[0].2,
            Some(Outcome::TooQuiet { tones: 0 })
        );
        // Who has left does not pause.
        room.leave(place, connection);
        room.began -= std::time::Duration::from_secs(5);
        assert!(!room.state(0.0).phones[0].paused);
    }

    #[test]
    fn the_pages_get_every_result_by_name() {
        let measured = Outcome::Measured {
            delay_ms: 124.0,
            spread_ms: 5.0,
            arrival_ms: 160.0,
            slowest_ms: 231.0,
            tones: 12,
        };
        assert_eq!(for_pages(measured)["result"], "measured");
        assert_eq!(for_pages(measured)["delay_ms"], 124.0);
        let quiet = for_pages(Outcome::TooQuiet { tones: 3 });
        assert_eq!(
            (&quiet["result"], &quiet["tones"]),
            (&"too_quiet".into(), &3.into())
        );
        let shaky = for_pages(Outcome::Unsteady { spread_ms: 40.0 });
        assert_eq!(shaky["result"], "unsteady");
    }

    fn party() -> Room {
        let room = Room::default();
        let song = |id: &str| crate::songs::Song {
            id: id.into(),
            ..Default::default()
        };
        let songs = ["x", "y", "z"].map(song).to_vec();
        room.set_songs(Songs::new(songs, Default::default()));
        room.accept(true);
        room
    }

    fn names(room: &Room) -> Vec<String> {
        let everybody = room.everybody().into_iter();
        everybody.map(|singer| singer.name).collect()
    }

    fn an_hour_later(room: &mut Room) {
        room.began -= std::time::Duration::from_millis(AWAY_MS as u64 + 1);
        room.tidy();
    }

    #[test]
    fn two_people_of_one_name_stay_who_they_are_after_a_restart() {
        let room = party();
        for id in ["a", "b"] {
            let (place, connection) = room.enter(hello(id, "Alex")).unwrap();
            room.hear(place, connection, &[]);
        }
        assert_eq!(names(&room), ["Alex", "Alex 2"]);
        let register = room.register();
        let room = party();
        room.restore(register);
        // The second one comes first.
        let (b, second) = room.enter(hello("b", "Alex")).unwrap();
        room.hear(b, second, &[]);
        assert_eq!(names(&room), ["Alex 2"]);
        room.set_people(names(&room));
        let phone = ("Alex 2 (iPhone)".to_string(), 0);
        assert_eq!(room.microphones(), [("Alex 2".to_string(), phone)]);
        assert_eq!(room.voice("Alex 2"), Voice::On);
        room.enter(hello("a", "Alex")).unwrap();
        assert_eq!(names(&room), ["Alex", "Alex 2"]);
    }

    #[test]
    fn nobody_is_renamed_while_the_evening_goes_on() {
        let room = party();
        let (organizer, one) = room.enter(hello("o", "Olga")).unwrap();
        room.toggle_organizer("o");
        room.organize(organizer, one, Order::Add { name: "Max".into() });
        room.enter(hello("m", "Max")).unwrap();
        assert_eq!(names(&room), ["Olga", "Max 2", "Max"]);
        let entered = room.everybody()[2].id.clone();
        room.organize(organizer, one, Order::Remove { singer: entered });
        // Turning the microphone on says hello again.
        let (place, two) = room.enter(hello("m", "Max")).unwrap();
        assert_eq!(names(&room), ["Olga", "Max 2"]);
        assert_eq!(
            room.answer(place, two, 0.0, None, None).unwrap().name,
            "Max 2"
        );
        // Another name is another matter.
        room.enter(hello("m", "Maxi")).unwrap();
        assert_eq!(names(&room), ["Olga", "Maxi"]);
    }

    #[test]
    fn who_waits_for_a_song_or_organizes_may_lock_the_phone_for_hours() {
        let mut room = party();
        for (id, name) in [("o", "Olga"), ("a", "Ada"), ("b", "Bob"), ("c", "Cleo")] {
            let (place, connection) = room.enter(hello(id, name)).unwrap();
            if ["a", "b"].contains(&id) {
                room.wish(place, connection, "x");
            }
            room.leave(place, connection);
        }
        room.toggle_organizer("o");
        an_hour_later(&mut room);
        assert_eq!(names(&room), ["Olga", "Ada", "Bob"]);
        assert_eq!(room.queue()[0].names(), ["Ada", "Bob"]);
        room.take_group().unwrap();
        an_hour_later(&mut room);
        assert_eq!(names(&room).len(), 3, "on the stage");
        room.leave_stage();
        an_hour_later(&mut room);
        assert_eq!(names(&room), ["Olga"]);
    }

    #[test]
    fn nobody_inherits_the_role_of_the_organizer_by_name() {
        let room = party();
        let (place, connection) = room.enter(hello("a", "Alex")).unwrap();
        room.hear(place, connection, &[]);
        let register = room.register();
        let room = party();
        room.restore(register);
        room.toggle_organizer("a");
        let (place, connection) = room.enter(hello("stranger", "alex")).unwrap();
        let pong = room.answer(place, connection, 0.0, None, None).unwrap();
        assert!(!pong.board.unwrap().organizer);
    }

    #[test]
    fn strange_ids_get_no_place() {
        let mut room = party();
        let (place, connection) = room.enter(hello("a", "Ada")).unwrap();
        let long = "x".repeat(MAX_ID + 1);
        for id in ["", "singer 1", &long] {
            assert!(room.enter(hello(id, "Bob")).is_none(), "{id:?}");
        }
        room.enter(hello("b", "Bob")).unwrap();
        room.leave(place, connection);
        an_hour_later(&mut room);
        assert_eq!(names(&room), ["Bob"]);
    }

    #[test]
    fn at_a_party_everybody_sings_into_the_own_phone() {
        let room = Room::default();
        room.set_people(vec!["Ada".into(), "Anna".into()]);
        let (anna, one) = room.enter(hello("n", "Anna")).unwrap();
        room.hear(anna, one, &[]);
        // In another mode, Ada sang into the phone of Anna.
        room.choose(anna, one, "Ada".into());
        assert_eq!(room.microphones()[0].0, "Ada");
        room.accept(true);
        let (ada, two) = room.enter(hello("a", "Ada")).unwrap();
        room.hear(ada, two, &[]);
        let mut chosen = room.microphones();
        chosen.sort();
        let own = |name: &str| (name.to_string(), (format!("{name} (iPhone)"), 0));
        assert_eq!(chosen, [own("Ada"), own("Anna")]);
    }

    #[test]
    fn the_organizer_gives_somebody_the_own_phone_back() {
        let room = party();
        for (id, name) in [("a", "Ada"), ("b", "Bob")] {
            let (place, connection) = room.enter(hello(id, name)).unwrap();
            room.hear(place, connection, &[]);
        }
        room.set_people(names(&room));
        room.toggle_organizer("b");
        let phone = ("Ada (iPhone)".to_string(), 0);
        let of = |name: &str| (name.to_string(), phone.clone());
        room.give("Bob", &phone);
        assert!(room.microphones().contains(&of("Bob")));
        let (bob, connection) = room.enter(hello("b", "Bob")).unwrap();
        let own = Order::Give {
            singer: "a".into(),
            choice: None,
        };
        room.organize(bob, connection, own);
        assert!(room.microphones().contains(&of("Ada")));
        assert_eq!(room.microphones().len(), 2);
    }

    #[test]
    fn a_locked_phone_is_named_before_the_song() {
        let room = party();
        let (place, connection) = room.enter(hello("a", "Ada")).unwrap();
        room.set_people(names(&room));
        assert_eq!(room.voice("Ada"), Voice::Off);
        room.leave(place, connection);
        assert_eq!(room.voice("Ada"), Voice::Away);
    }

    #[test]
    fn who_was_removed_does_not_come_back_from_the_stage() {
        let room = party();
        let (olga, one) = room.enter(hello("o", "Olga")).unwrap();
        room.toggle_organizer("o");
        room.organize(olga, one, Order::Add { name: "Opa".into() });
        let opa = room.everybody()[1].id.clone();
        for singers in [vec![opa.clone()], vec!["o".into(), opa.clone()]] {
            let song = ["x", "y"][singers.len() - 1].to_string();
            room.organize(olga, one, Order::Assign { song, singers });
        }
        room.take_group().unwrap();
        room.organize(olga, one, Order::Remove { singer: opa });
        room.return_group();
        assert!(room.queue().is_empty());
        assert_eq!(room.board().open[0].names, ["Olga"]);
    }

    #[test]
    fn a_page_that_stayed_open_notices_the_songs_of_a_new_game() {
        let earlier = party().board().songs;
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert!(party().board().songs > earlier);
        assert_eq!(Room::default().board().songs, 0);
    }
}
