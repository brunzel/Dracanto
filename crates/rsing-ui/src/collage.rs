//! Pure lifecycle and layout model for the menu background video collage.
//!
//! Media decoding/playback stays in `rsing-bin`; this module owns bounded
//! slot selection, foreground rotation, freshness replacement and bubble
//! physics so those behaviours are deterministic and headless-testable.

use crate::background::{advance_bubble, resolve_collisions, Bubble};
use crate::rng::Lcg;

pub const SLOT_LIFETIME_MIN_MS: f64 = 60_000.0;
pub const SLOT_LIFETIME_MAX_MS: f64 = 120_000.0;
pub const RADIUS_MIN: f64 = 0.10;
pub const RADIUS_MAX: f64 = 0.20;
pub const SPEED_MIN: f64 = 0.008;
pub const SPEED_MAX: f64 = 0.020;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollageSlot {
    pub entry: usize,
    pub bubble: Bubble,
    pub is_foreground: bool,
    pub foreground_until_ms: f64,
    pub replace_at_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollageAction {
    Foreground { old: Option<usize>, new: usize },
    Replace { slot: usize, entry: usize },
}

#[derive(Clone, Debug)]
pub struct CollageModel {
    pool_len: usize,
    pub slots: Vec<CollageSlot>,
    /// Decorative bubbles that fill missing video slots and participate in
    /// the same collision field.
    pub decorative: Vec<Bubble>,
    pub suspended: bool,
    foreground: Option<usize>,
    rng: Lcg,
    pick_cursor: usize,
}

impl CollageModel {
    pub fn new(pool_len: usize, count: usize, seed: u64, now_ms: f64) -> Self {
        let target_count = count.clamp(1, 6);
        let mut rng = Lcg(seed);
        let mut entries: Vec<usize> = (0..pool_len).collect();
        shuffle(&mut entries, &mut rng);
        let slots: Vec<CollageSlot> = entries
            .into_iter()
            .take(target_count)
            .map(|entry| CollageSlot {
                entry,
                bubble: random_bubble(&mut rng),
                is_foreground: false,
                foreground_until_ms: 0.0,
                replace_at_ms: now_ms + rng.uniform(SLOT_LIFETIME_MIN_MS, SLOT_LIFETIME_MAX_MS),
            })
            .collect();
        let decorative = (0..target_count.saturating_sub(slots.len()))
            .map(|_| random_decorative_bubble(&mut rng))
            .collect();
        Self {
            pool_len,
            slots,
            decorative,
            suspended: false,
            foreground: None,
            rng,
            pick_cursor: 0,
        }
    }

    pub fn foreground(&self) -> Option<usize> {
        self.foreground
    }

    pub fn set_suspended(&mut self, suspended: bool) {
        self.suspended = suspended;
        for slot in &mut self.slots {
            slot.bubble.frozen = suspended;
        }
    }

    pub fn tick(
        &mut self,
        now_ms: f64,
        dt_ms: f64,
        width: f64,
        height: f64,
        foreground_tenure_ms: f64,
    ) -> Vec<CollageAction> {
        let reduced = crate::motion::policy().reduced();
        let dt_ms = if reduced { 0. } else { dt_ms.clamp(0.0, 100.0) };
        for bubble in &mut self.decorative {
            advance_bubble(bubble, width, height, dt_ms);
        }
        if !self.suspended {
            for slot in &mut self.slots {
                advance_bubble(&mut slot.bubble, width, height, dt_ms);
            }
        }
        let mut bubbles = self.decorative.clone();
        if !self.suspended {
            bubbles.extend(self.slots.iter().map(|slot| slot.bubble));
        }
        if !reduced {
            resolve_collisions(&mut bubbles, width, height);
        }
        for (decorative, bubble) in self.decorative.iter_mut().zip(bubbles.iter().copied()) {
            *decorative = bubble;
        }
        if !self.suspended {
            for (slot, bubble) in self
                .slots
                .iter_mut()
                .zip(bubbles.into_iter().skip(self.decorative.len()))
            {
                slot.bubble = bubble;
            }
        }
        if self.suspended || self.slots.is_empty() {
            return Vec::new();
        }

        let tenure = foreground_tenure_ms.max(1.0);
        let mut actions = Vec::new();
        let mut replaced_by_rotation = None;
        match self.foreground {
            None => {
                self.foreground = Some(0);
                self.slots[0].is_foreground = true;
                self.slots[0].foreground_until_ms = now_ms + tenure;
                actions.push(CollageAction::Foreground { old: None, new: 0 });
            }
            Some(old) if now_ms >= self.slots[old].foreground_until_ms => {
                let new = if self.slots.len() == 1 {
                    old
                } else {
                    (old + 1) % self.slots.len()
                };
                if new != old {
                    self.slots[old].is_foreground = false;
                    self.slots[new].is_foreground = true;
                    self.foreground = Some(new);
                }
                self.slots[new].foreground_until_ms = now_ms + tenure;
                actions.push(CollageAction::Foreground {
                    old: Some(old),
                    new,
                });
                if let Some(entry) = self.pick_replacement(old) {
                    self.assign_replacement(old, entry, now_ms);
                    actions.push(CollageAction::Replace { slot: old, entry });
                    replaced_by_rotation = Some(old);
                }
            }
            Some(_) => {}
        }

        for slot in 0..self.slots.len() {
            if Some(slot) == self.foreground
                || Some(slot) == replaced_by_rotation
                || now_ms < self.slots[slot].replace_at_ms
            {
                continue;
            }
            if let Some(entry) = self.pick_replacement(slot) {
                self.assign_replacement(slot, entry, now_ms);
                actions.push(CollageAction::Replace { slot, entry });
            }
        }
        actions
    }

    fn assign_replacement(&mut self, slot: usize, entry: usize, now_ms: f64) {
        self.slots[slot].entry = entry;
        self.slots[slot].replace_at_ms =
            now_ms + self.rng.uniform(SLOT_LIFETIME_MIN_MS, SLOT_LIFETIME_MAX_MS);
    }

    fn pick_replacement(&mut self, slot: usize) -> Option<usize> {
        if self.pool_len == 0 {
            return None;
        }
        for offset in 0..self.pool_len {
            let candidate = (self.pick_cursor + offset) % self.pool_len;
            let used_elsewhere = self
                .slots
                .iter()
                .enumerate()
                .any(|(i, shown)| i != slot && shown.entry == candidate);
            if !used_elsewhere && (self.pool_len == 1 || candidate != self.slots[slot].entry) {
                self.pick_cursor = (candidate + 1) % self.pool_len;
                return Some(candidate);
            }
        }
        let candidate = (self.slots[slot].entry + 1) % self.pool_len;
        self.pick_cursor = (candidate + 1) % self.pool_len;
        Some(candidate)
    }
}

fn random_bubble(rng: &mut Lcg) -> Bubble {
    Bubble {
        x: rng.uniform(0.2, 0.8),
        y: rng.uniform(0.2, 0.8),
        vx: rng.sign() * rng.uniform(SPEED_MIN, SPEED_MAX),
        vy: rng.sign() * rng.uniform(SPEED_MIN, SPEED_MAX),
        r_frac: rng.uniform(RADIUS_MIN, RADIUS_MAX),
        frozen: false,
    }
}

fn random_decorative_bubble(rng: &mut Lcg) -> Bubble {
    Bubble {
        x: rng.uniform(0.15, 0.85),
        y: rng.uniform(0.15, 0.85),
        vx: rng.sign() * rng.uniform(0.004, 0.012),
        vy: rng.sign() * rng.uniform(0.004, 0.012),
        r_frac: rng.uniform(0.12, 0.25),
        frozen: false,
    }
}

fn shuffle(values: &mut [usize], rng: &mut Lcg) {
    for i in (1..values.len()).rev() {
        let j = rng.below(i + 1);
        values.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_distinct_bounded_slots_and_decorative_fill() {
        let model = CollageModel::new(3, 6, 7, 0.0);
        assert_eq!(model.slots.len(), 3);
        assert_eq!(model.decorative.len(), 3);
        let mut entries: Vec<_> = model.slots.iter().map(|slot| slot.entry).collect();
        entries.sort_unstable();
        entries.dedup();
        assert_eq!(entries.len(), 3);
    }

    #[test]
    fn foreground_rotates_and_replaces_the_outgoing_slot() {
        let mut model = CollageModel::new(4, 3, 11, 0.0);
        let first = model.tick(0.0, 16.0, 1280.0, 720.0, 10_000.0);
        assert_eq!(first, [CollageAction::Foreground { old: None, new: 0 }]);
        let old_entry = model.slots[0].entry;
        let actions = model.tick(10_001.0, 16.0, 1280.0, 720.0, 10_000.0);
        assert!(actions.contains(&CollageAction::Foreground {
            old: Some(0),
            new: 1,
        }));
        assert!(actions.iter().any(|action| matches!(
            action,
            CollageAction::Replace { slot: 0, entry } if *entry != old_entry
        )));
        assert_eq!(model.foreground(), Some(1));
    }

    #[test]
    fn single_slot_rotates_in_place_without_stalling() {
        let mut model = CollageModel::new(2, 1, 13, 0.0);
        model.tick(0.0, 0.0, 1280.0, 720.0, 5_000.0);
        let old_entry = model.slots[0].entry;
        let actions = model.tick(5_001.0, 16.0, 1280.0, 720.0, 5_000.0);
        assert!(actions.contains(&CollageAction::Foreground {
            old: Some(0),
            new: 0,
        }));
        assert_ne!(model.slots[0].entry, old_entry);
    }

    #[test]
    fn suspension_freezes_timing_and_motion() {
        let mut model = CollageModel::new(3, 2, 17, 0.0);
        model.tick(0.0, 0.0, 1280.0, 720.0, 1_000.0);
        let before = model.slots.clone();
        model.set_suspended(true);
        assert!(model
            .tick(5_000.0, 100.0, 1280.0, 720.0, 1_000.0)
            .is_empty());
        for (before, after) in before.iter().zip(&model.slots) {
            assert_eq!(
                (before.bubble.x, before.bubble.y),
                (after.bubble.x, after.bubble.y)
            );
        }
    }

    #[test]
    fn long_rotation_run_stays_bounded_and_distinct() {
        let mut model = CollageModel::new(12, 6, 23, 0.0);
        for step in 0..20_000 {
            let now = step as f64 * 16.0;
            model.tick(now, 16.0, 1920.0, 1080.0, 250.0);
            assert_eq!(model.slots.len(), 6);
            assert!(model.slots.iter().all(|slot| slot.entry < 12));
            let foreground = model.slots.iter().filter(|slot| slot.is_foreground).count();
            assert_eq!(foreground, 1);
            let mut entries: Vec<_> = model.slots.iter().map(|slot| slot.entry).collect();
            entries.sort_unstable();
            entries.dedup();
            assert_eq!(entries.len(), 6);
        }
    }
}
