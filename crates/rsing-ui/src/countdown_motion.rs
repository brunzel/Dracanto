//! Observes the semantic countdown and successful starts; it cannot start audio.
#[derive(Debug, Default)]
pub struct CountdownMotion {
    number: Option<u8>,
    start: Option<u64>,
    wave: Option<f64>,
    opening: Option<f64>,
}
impl CountdownMotion {
    pub fn observe(&mut self, remaining: Option<f64>, start: Option<u64>) {
        let number = remaining
            .filter(|v| v.is_finite() && *v > 0.)
            .map(|v| (v / 1000.).ceil().clamp(1., 3.) as u8);
        if number != self.number {
            self.number = number;
            self.wave = number.map(|_| 0.);
        }
        if let Some(revision) = start {
            if self.start != Some(revision) {
                self.start = Some(revision);
                self.opening = Some(0.);
            }
        }
    }
    pub fn advance(&mut self, dt: f64) {
        let dt = if dt.is_finite() { dt.max(0.) } else { 0. };
        for (age, limit) in [(&mut self.wave, 420.), (&mut self.opening, 240.)] {
            if let Some(t) = age {
                *t += dt;
                if *t >= limit {
                    *age = None;
                }
            }
        }
    }
    pub fn wave_age_ms(&self) -> Option<f64> {
        self.wave
    }
    pub fn opening_age_ms(&self) -> Option<f64> {
        self.opening
    }
    pub fn strength(&self) -> f32 {
        match self.number {
            Some(3) => 0.55,
            Some(2) => 0.75,
            _ => 1.,
        }
    }
    pub fn settle(&mut self) {
        self.wave = None;
        self.opening = None;
    }
    /// Forget the numbers. A song that has begun does not begin again.
    pub fn clear(&mut self) {
        *self = Self {
            start: self.start,
            ..Self::default()
        };
    }
}
