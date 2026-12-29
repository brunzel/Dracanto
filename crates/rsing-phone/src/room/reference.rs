//! A short rolling copy for assigned phone microphones. Each socket has its
//! own cursor. Slow receivers skip old sound instead of building a backlog.
use super::Room;
use rsing_audio::PlaybackReference;
use std::collections::{HashMap, VecDeque};
use std::sync::{MutexGuard, PoisonError};

const LIMIT: usize = 4096;

#[derive(Default)]
pub(super) struct Stream {
    epoch: u32,
    end: i64,
    anchor: f64,
    frames: VecDeque<[i16; 2]>,
    assigned: Vec<String>,
    delays: HashMap<String, (f64, f64)>,
}

impl Room {
    fn stream(&self) -> MutexGuard<'_, Stream> {
        self.reference
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stop_reference(&self) {
        let mut stream = self.stream();
        if stream.epoch != 0 || !stream.assigned.is_empty() {
            *stream = Stream::default();
        }
    }

    pub fn publish_reference<'a>(
        &self,
        packet: &PlaybackReference,
        position_ms: f64,
        assigned: impl Iterator<Item = &'a str>,
    ) {
        let assigned: Vec<_> = assigned.map(str::to_owned).collect();
        if assigned.is_empty() {
            self.stop_reference();
            return;
        }
        let mut stream = self.stream();
        if stream.epoch != packet.epoch || stream.end != packet.first {
            stream.frames.clear();
            stream.delays.clear();
            stream.epoch = packet.epoch;
        }
        stream.delays.retain(|name, _| assigned.contains(name));
        stream.assigned = assigned;
        stream.end = packet.first + packet.frames.len() as i64;
        if !packet.frames.is_empty() {
            stream.anchor = position_ms - self.now_ms();
            stream.frames.extend(&packet.frames);
            let discard = stream.frames.len().saturating_sub(LIMIT);
            stream.frames.drain(..discard);
        }
    }

    pub fn automatic_delay(&self, name: &str) -> Option<f64> {
        let (ms, at) = *self.stream().delays.get(name)?;
        (self.now_ms() - at < 500.).then_some(ms)
    }

    pub(super) fn forget_delay(&self, name: &str) {
        self.stream().delays.remove(name);
    }

    /// Reply only to a current connection that opted in with a voice packet.
    /// The empty frame explicitly ends the previous stream.
    pub(crate) fn reference_reply(
        &self,
        place: usize,
        connection: u64,
        cursor: &mut Option<(u32, i64)>,
        epoch: Option<u32>,
        delay: Option<f64>,
    ) -> Option<Vec<u8>> {
        let name = self.with(place, connection, |phone| phone.input.name().to_owned())?;
        let mut stream = self.stream();
        if !stream.assigned.contains(&name) || stream.frames.is_empty() {
            return cursor.take().map(|_| Vec::new());
        }
        if epoch == Some(stream.epoch) && cursor.is_some_and(|(id, _)| id == stream.epoch) {
            if let Some(ms) = delay.filter(|d| (0.0..=500.).contains(d)) {
                stream.delays.insert(name, (ms, self.now_ms()));
            } else {
                stream.delays.remove(&name);
            }
        }
        let oldest = stream.end - stream.frames.len() as i64;
        let first = match *cursor {
            Some((id, next)) if id == stream.epoch && next <= stream.end => next.max(oldest),
            _ => oldest,
        };
        if first == stream.end {
            return None;
        }
        // Little endian: epoch, first sample, song minus host clock, stereo PCM16.
        let mut packet = Vec::with_capacity(16 + 4 * (stream.end - first) as usize);
        packet.extend(stream.epoch.to_le_bytes());
        packet.extend(u32::try_from(first).ok()?.to_le_bytes());
        packet.extend(stream.anchor.to_le_bytes());
        for [l, r] in stream.frames.iter().skip((first - oldest) as usize) {
            packet.extend(l.to_le_bytes());
            packet.extend(r.to_le_bytes());
        }
        *cursor = Some((stream.epoch, stream.end));
        Some(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::Hello;
    #[test]
    fn only_a_current_assigned_phone_receives_new_sound_and_reports_delay() {
        let room = Room::default();
        let join = |id| {
            room.enter(Hello {
                id,
                name: id,
                device: "test",
                kind: "",
                model: "",
            })
            .unwrap()
        };
        let (p, c) = join("one");
        let (guest, other) = join("two");
        let name = room
            .with(p, c, |phone| phone.input.name().to_owned())
            .unwrap();
        let frame = PlaybackReference {
            epoch: 7,
            first: 1600,
            frames: vec![[1, -2]; LIMIT + 1],
        };
        room.publish_reference(&frame, 100., std::iter::once(name.as_str()));
        let mut cursor = None;
        assert!(room
            .reference_reply(guest, other, &mut cursor, None, None)
            .is_none());
        assert!(room
            .reference_reply(p, c + 1, &mut cursor, None, None)
            .is_none());
        let bytes = room.reference_reply(p, c, &mut cursor, None, None).unwrap();
        assert_eq!(bytes.len(), 16 + 4 * LIMIT);
        assert_eq!(&bytes[4..8], &1601u32.to_le_bytes());
        assert_eq!(&bytes[16..20], &[1, 0, 254, 255]);
        assert!(room
            .reference_reply(p, c, &mut cursor, Some(6), Some(80.))
            .is_none());
        assert_eq!(room.automatic_delay(&name), None);
        assert!(room
            .reference_reply(p, c, &mut cursor, Some(7), Some(80.))
            .is_none());
        assert_eq!(room.automatic_delay(&name), Some(80.));
        room.stop_reference();
        assert_eq!(room.automatic_delay(&name), None);
        assert_eq!(
            room.reference_reply(p, c, &mut cursor, Some(7), Some(80.)),
            Some(vec![])
        );
    }
}
