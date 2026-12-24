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
    pub beat: Option<f32>,
    pub role: StageRole,
    pub policy: MotionPolicy,
    /// Only while somebody sings.
    pub song: Option<Song>,
}
/// What the running song adds to the light.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Song {
    /// Light of the beat, 0 to 1.
    pub light: f32,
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
pub fn pulse(frame: StageFrame) -> f32 {
    if frame.policy.reduced() {
        return 0.;
    }
    frame
        .beat
        .filter(|p| p.is_finite())
        .map_or(0., |p| (1. - p.clamp(0., 1.)).powi(4))
        * frame.policy.amplitude()
}
/// Common limit of all lights that change with the music.
pub const MAX_LIGHT: f32 = 0.18;
/// The beat may lighten the picture by less than a tenth.
const MAX_BEAT: f32 = 0.13;
/// Opacity of the light behind the notes on the beat.
pub fn beat_alpha(song: Song, policy: MotionPolicy) -> f32 {
    let strength = 0.05 + 0.06 * song.chorus.clamp(0., 1.);
    (strength * song.light.clamp(0., 1.) * policy.amplitude()).min(MAX_BEAT)
}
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
    let mut intensity = (0.075 + 0.04 * pulse(frame)) * gain;
    if let Some(song) = frame.song {
        // Verses are calm, a chorus and good singers warm the stage up.
        intensity *= (0.7 + 0.8 * song.heat.clamp(0., 1.)) * (1. + 1.2 * song.chorus);
        let beat = beat_alpha(song, frame.policy);
        if beat > 0. {
            let light = ACCENT.lerp(ACCENT2, 0.35).with_alpha(beat);
            list.soft_light(-w * 0.15, h * 0.05, w * 1.3, h * 0.95, light);
        }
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
