//! Read-only musical lighting, rendered below interactive and lyric content.
use crate::motion::MotionPolicy;
use rsing_render::{DrawList, ACCENT, ACCENT2};
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum StageRole {
    #[default]
    Menu,
    Data,
    Preview,
    Countdown,
    Singing,
    Results,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct StageFrame {
    pub time_ms: f64,
    pub opening_ms: Option<f64>,
    pub role: StageRole,
    pub policy: MotionPolicy,
    /// Only while somebody sings.
    pub song: Option<Song>,
}
/// What the running song adds to the light.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Song {
    /// Strength of the chorus, 0 to 1.
    pub chorus: f32,
    /// Form of the singers, 0 to 1.
    pub heat: f32,
}
thread_local! {static FRAME:std::cell::Cell<Option<StageFrame>>=const{std::cell::Cell::new(None)};}
pub fn publish(frame: StageFrame) {
    FRAME.with(|f| f.set(Some(frame)));
}
pub fn current() -> Option<StageFrame> {
    FRAME.with(|f| f.get())
}
pub fn musical_phase(audio_ms: f64, bpm: f64, gap_ms: f64) -> Option<f32> {
    if !audio_ms.is_finite() || !bpm.is_finite() || bpm <= 0. || !gap_ms.is_finite() {
        return None;
    }
    let phase = rsing_format::timing::ms_to_beat(audio_ms, bpm, gap_ms) / 4.;
    phase.is_finite().then(|| phase.rem_euclid(1.) as f32)
}
/// Common limit of all lights that change with the music.
pub const MAX_LIGHT: f32 = 0.18;
/// The beams wander, but their strength follows the song and the singers only: a light
/// that swings with the beat or a timer would flicker all evening.
pub fn draw_stage(list: &mut DrawList, frame: StageFrame, w: f32, h: f32) {
    let time = if frame.policy.reduced() {
        0.
    } else {
        frame.time_ms as f32 / 1000.
    };
    let gain = match frame.role {
        StageRole::Data => 0.45,
        StageRole::Singing => 0.25,
        StageRole::Results => 0.75,
        _ => 1.,
    };
    let mut intensity = 0.075 * gain;
    if let Some(song) = frame.song {
        // Verses are calm, a chorus and good singers warm the stage up.
        intensity *= (0.7 + 0.8 * song.heat.clamp(0., 1.)) * (1. + 1.2 * song.chorus);
    }
    let intensity = intensity.min(MAX_LIGHT);
    for (i, period, color) in [(0., 8., ACCENT), (1., 11., ACCENT2)] {
        let sweep = (time * std::f32::consts::TAU / period + i * 2.).sin() * 0.19;
        list.soft_beam(
            [w * (0.2 + i * 0.6), -h * 0.12],
            [w * (0.5 + sweep), h * 0.9],
            w * 0.48,
            color.with_alpha(intensity),
        );
    }
}

/// Actual-start light, behind notes/HUD in both fallback and video compositions.
pub fn draw_opening(list: &mut DrawList, frame: StageFrame, w: f32, h: f32) {
    if frame.policy.reduced() {
        return;
    }
    if let Some(age) = frame
        .opening_ms
        .filter(|v| v.is_finite() && (0. ..240.).contains(v))
    {
        let a = (1. - age as f32 / 240.) * 0.14;
        list.soft_light(-w * 0.25, 0., w * 0.7, h, ACCENT.with_alpha(a));
        list.soft_light(w * 0.55, 0., w * 0.7, h, ACCENT2.with_alpha(a));
    }
}
