//! Who is connected, and what their phones have reported.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::calibration::{median, quantile, Heard, Outcome};

/// As many people as may sing at once.
pub const MAX_PHONES: usize = rsing_platform::mic::MAX_PLAYERS;
/// The readings of a whole calibration have to fit, 100 a second.
const KEPT: usize = 2000;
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

struct Phone {
    id: String,
    name: String,
    device: String,
    /// Which connection owns this place; `None` while the phone is away.
    connection: Option<u64>,
    heard: VecDeque<Heard>,
    round_trip_ms: Option<f64>,
    outcome: Option<Outcome>,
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
    pitch: Option<f64>,
    level_db: Option<f64>,
    /// From the middle of the sound behind a pitch to its arrival, without the
    /// delay of the recording: what detection and network add.
    transfer_ms: f64,
    transfer_95_ms: f64,
    transfer_max_ms: f64,
    round_trip_ms: Option<f64>,
    outcome: Option<Outcome>,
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
            heard: VecDeque::new(),
            round_trip_ms: None,
            outcome: None,
        };
        match phones.get_mut(place) {
            Some(known) if known.id == id => {
                // The same phone keeps what was measured.
                known.name = phone.name;
                known.device = phone.device;
                known.connection = phone.connection;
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
                phone.heard.push_back(Heard {
                    time_ms,
                    arrived_ms,
                    pitch,
                    level_db,
                });
            }
            let surplus = phone.heard.len().saturating_sub(KEPT);
            phone.heard.drain(..surplus);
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
            phone.outcome.clone()
        })?;
        Some(Pong {
            sent,
            host: self.now_ms(),
            place,
            calibration,
            outcome: outcome.and_then(|outcome| serde_json::to_value(outcome).ok()),
        })
    }

    /// Tell the phones when the song time of the tones was 0; `None` at the end.
    pub fn set_calibration(&self, began_ms: Option<f64>) {
        self.inside().calibration = began_ms;
    }

    /// Judge what the phones heard. Returns name, device and result of each one.
    pub fn evaluate(&self, began_ms: f64) -> Vec<(String, String, Outcome)> {
        let mut inside = self.inside();
        let here = inside.phones.iter_mut().filter(|p| p.connection.is_some());
        here.map(|phone| {
            let heard: Vec<_> = phone.heard.iter().copied().collect();
            let outcome = crate::calibration::evaluate(&heard, began_ms);
            phone.outcome = Some(outcome.clone());
            (phone.name.clone(), phone.device.clone(), outcome)
        })
        .collect()
    }

    /// Everything that the page at the computer shows, with `curve_ms` of the voice.
    pub fn state(&self, curve_ms: f64) -> State {
        let now = self.now_ms();
        let inside = self.inside();
        let show = |(place, phone): (usize, &Phone)| {
            let recent = || {
                let recent = phone.heard.iter().rev();
                recent.take_while(|heard| now - heard.arrived_ms < RECENT_MS)
            };
            let transfer = || recent().map(|heard| heard.arrived_ms - heard.time_ms);
            let newest = recent().next().filter(|h| now - h.arrived_ms < 500.0);
            let curve = recent().take_while(|heard| now - heard.time_ms < curve_ms);
            Shown {
                place,
                name: phone.name.clone(),
                device: phone.device.clone(),
                connected: phone.connection.is_some(),
                pitch: newest.and_then(|heard| heard.pitch),
                level_db: newest.map(|heard| heard.level_db),
                transfer_ms: median(transfer()),
                transfer_95_ms: quantile(transfer(), 0.95),
                transfer_max_ms: quantile(transfer(), 1.0),
                round_trip_ms: phone.round_trip_ms,
                outcome: phone.outcome.clone(),
                curve: curve
                    .map(|heard| (now - heard.time_ms, heard.pitch))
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
        assert_eq!(room.inside().phones[0].heard.len(), KEPT);
    }
}
