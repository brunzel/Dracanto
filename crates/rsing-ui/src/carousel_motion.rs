//! Selection presentation never requests or retains media.
use crate::motion::{ease, MotionPolicy, MotionPose};
#[derive(Debug, Default)]
pub struct CarouselMotion {
    selection: Option<(u64, usize)>,
    age: f64,
    dwell: f64,
    arrived: bool,
    arrival: Option<f64>,
}
impl CarouselMotion {
    pub fn select(&mut self, revision: u64, current: usize) {
        if self.selection != Some((revision, current)) {
            *self = Self {
                selection: Some((revision, current)),
                ..Self::default()
            };
        }
    }
    /// Skip the change of the captions: while songs fly past, two half
    /// transparent titles would make both unreadable.
    pub fn show_at_once(&mut self) {
        self.age = 1000.;
    }
    pub fn advance(&mut self, dt: f64, distance: f64, policy: MotionPolicy) {
        let dt = if dt.is_finite() { dt.max(0.) } else { 0. };
        self.age = (self.age + dt).min(1000.);
        if policy.reduced() {
            self.arrived = true;
            self.arrival = None;
            self.age = 1000.;
            return;
        }
        if let Some(age) = &mut self.arrival {
            *age += dt;
            if *age >= 220. {
                self.arrival = None;
            }
        }
        if !self.arrived && self.selection.is_some() {
            if distance.is_finite() && distance.abs() < 0.005 {
                self.dwell += dt;
            } else {
                self.dwell = 0.;
            }
            if self.dwell >= 90. {
                self.arrived = true;
                self.arrival = Some(0.);
            }
        }
    }
    pub fn arrival_age_ms(&self) -> Option<f64> {
        self.arrival
    }
    pub fn metadata_pose(&self, incoming: bool, policy: MotionPolicy) -> MotionPose {
        let t = if policy.reduced() {
            1.
        } else {
            ease(self.age / 160.)
        };
        MotionPose {
            offset: [
                0.,
                if incoming { 6. * (1. - t) } else { -6. * t } * policy.amplitude(),
            ],
            alpha: if incoming { t } else { 1. - t },
        }
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
