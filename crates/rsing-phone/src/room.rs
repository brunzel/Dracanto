//! Who is connected, and what their phones have reported.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use rsing_scoring::delay_tones::{evaluate, median, quantile, Heard, Outcome};

/// As many people as may sing at once.
pub const MAX_PHONES: usize = rsing_platform::mic::MAX_PLAYERS;
/// The readings of a whole calibration have to fit, 100 a second.
const KEPT: usize = 2000;
/// A phone sends 50 times a second. This much silence means that its recording rests,
/// for example because the screen is locked.
const PAUSE_MS: f64 = 1000.0;
/// The network figures speak of the last ten seconds.
const RECENT_MS: f64 = 10_000.0;
const MAX_NAME: usize = 20;
const MAX_DEVICE: usize = 200;

/// What a phone sends.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromPhone {
    Hello {
        /// Chosen by the page, so that a phone gets its place back.
        id: String,
        name: String,
        device: String,
    },
    Ping {
        sent: f64,
        round_trip: Option<f64>,
    },
    /// Time, pitch and level of each reading.
    Voice {
        readings: Vec<(f64, Option<f64>, f64)>,
    },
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
}

#[derive(Clone, Copy)]
struct Reading {
    heard: Heard,
    level_db: f64,
}

struct Phone {
    id: String,
    name: String,
    device: String,
    /// Which connection owns this place; `None` while the phone is away.
    connection: Option<u64>,
    /// When it connected.
    entered_ms: f64,
    readings: VecDeque<Reading>,
    round_trip_ms: Option<f64>,
    outcome: Option<Outcome>,
}

impl Phone {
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
}

pub struct Room {
    began: Instant,
    inside: Mutex<Inside>,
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
            inside: Mutex::default(),
        }
    }
}

impl Room {
    /// The clock of the computer, for everybody.
    pub fn now_ms(&self) -> f64 {
        self.began.elapsed().as_secs_f64() * 1000.0
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().expect("room")
    }

    /// Give a phone its place back or a free one. `None` if the room is full.
    pub fn enter(&self, id: &str, name: &str, device: &str) -> Option<(usize, u64)> {
        let entered_ms = self.now_ms();
        let mut inside = self.inside();
        inside.connections += 1;
        let connection = inside.connections;
        let phones = &mut inside.phones;
        let place = phones
            .iter()
            .position(|phone| phone.id == id)
            .or_else(|| (phones.len() < MAX_PHONES).then_some(phones.len()))
            .or_else(|| phones.iter().position(|phone| phone.connection.is_none()))?;
        let phone = Phone {
            id: id.to_string(),
            name: clean(name, MAX_NAME),
            device: clean(device, MAX_DEVICE),
            connection: Some(connection),
            entered_ms,
            readings: VecDeque::new(),
            round_trip_ms: None,
            outcome: None,
        };
        match phones.get_mut(place) {
            Some(known) if known.id == id => {
                // The same phone keeps what was measured.
                known.name = phone.name;
                known.device = phone.device;
                known.connection = phone.connection;
                known.entered_ms = phone.entered_ms;
            }
            Some(other) => *other = phone,
            None => phones.push(phone),
        }
        Some((place, connection))
    }

    pub fn leave(&self, place: usize, connection: u64) {
        self.with(place, connection, |phone| phone.connection = None);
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
        self.with(place, connection, |phone| {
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
        })
        .is_some()
    }

    /// `None` once another connection has taken over the place.
    pub fn answer(
        &self,
        place: usize,
        connection: u64,
        sent: f64,
        round_trip: Option<f64>,
    ) -> Option<Pong> {
        let calibration = self.inside().calibration;
        let outcome = self.with(place, connection, |phone| {
            phone.round_trip_ms = round_trip;
            phone.outcome
        })?;
        Some(Pong {
            sent,
            host: self.now_ms(),
            place,
            calibration,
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
        State {
            phones: inside.phones.iter().enumerate().map(show).collect(),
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

    #[test]
    fn a_phone_gets_its_place_back_and_the_old_connection_loses_it() {
        let room = Room::default();
        let (first, old) = room.enter("a", "Ada", "").unwrap();
        let (second, _) = room.enter("b", "Bob", "").unwrap();
        assert_eq!((first, second), (0, 1));
        assert!(room.hear(first, old, &[(1.0, Some(9.0), -20.0)]));

        let (again, new) = room.enter("a", "Ada\n", "").unwrap();
        assert_eq!(again, first);
        assert!(!room.hear(first, old, &[(2.0, None, -20.0)]));
        // The late end of the old connection does not send the phone away.
        room.leave(first, old);
        assert!(room.answer(first, new, 5.0, Some(4.0)).is_some());
        let state = room.state(1000.0);
        assert!(state.phones[0].connected);
        assert_eq!(state.phones[0].name, "Ada");
        assert_eq!(state.phones[0].curve.len(), 1);
    }

    #[test]
    fn a_full_room_gives_away_only_places_of_phones_that_left() {
        let room = Room::default();
        let phones: Vec<_> = (0..MAX_PHONES)
            .map(|phone| room.enter(&phone.to_string(), "", "").unwrap())
            .collect();
        assert!(room.enter("late", "", "").is_none());
        let (place, connection) = phones[2];
        room.leave(place, connection);
        assert_eq!(room.enter("late", "", "").unwrap().0, place);
    }

    #[test]
    fn keeps_a_bounded_number_of_readings() {
        let room = Room::default();
        let (place, connection) = room.enter("a", "", "").unwrap();
        for _ in 0..30 {
            room.hear(place, connection, &[(0.0, None, -90.0); 100]);
        }
        assert_eq!(room.inside().phones[0].readings.len(), KEPT);
    }

    #[test]
    fn a_phone_in_standby_is_paused_and_not_judged() {
        let mut room = Room::default();
        let (place, connection) = room.enter("a", "Ada", "").unwrap();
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
}
