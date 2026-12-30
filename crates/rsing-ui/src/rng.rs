//! Repeatable random numbers for decoration.

/// Linear congruential generator: the same seed gives the same picture.
#[derive(Clone, Debug)]
pub(crate) struct Lcg(pub u64);

impl Lcg {
    /// Another sequence at every start of the game.
    pub fn from_system() -> Self {
        use std::hash::BuildHasher;
        Self(std::hash::RandomState::new().hash_one("songs"))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    pub fn uniform(&mut self, low: f64, high: f64) -> f64 {
        let value = (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64;
        low + (high - low) * value
    }

    /// A number below `upper`, from the high bits: the low ones repeat soon.
    pub fn below(&mut self, upper: usize) -> usize {
        (self.next_u64() >> 32) as usize % upper.max(1)
    }

    /// Every order is equally likely.
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for last in (1..values.len()).rev() {
            values.swap(last, self.below(last + 1));
        }
    }

    pub fn sign(&mut self) -> f64 {
        if self.below(2) == 0 {
            -1.0
        } else {
            1.0
        }
    }
}
