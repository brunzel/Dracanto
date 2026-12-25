//! The video of the song while `V` plays. It follows the sound and the VideoGap of
//! the chart, which the author changes while watching: within the pictures that
//! are decoded already at once, and beyond them by opening the video again.

use super::*;
use crate::song_video::{Layer, Picture, Slot, Worker as Videos};
use rsing_audio::SongClock;
use rsing_ui::editor::VideoPlace;
use rsing_video::{Reach, VideoRenderer, WindowConfig};

/// A held key changes the gap every 125 ms. Only after the last change it is worth
/// opening the video again.
const SETTLED: Duration = Duration::from_millis(200);
const FADE: Duration = Duration::from_millis(250);

/// What to do with the video in this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Show,
    /// It has no picture for this place, so the last one stays.
    Hold,
    Open,
}

/// Where the video has to be. Each jump of the song or of the gap opens it at most
/// once, or a file that cannot be there would be opened for ever.
#[derive(Debug, Default)]
struct Aim {
    /// Song position and gap of the last frame.
    last: Option<(f64, f64)>,
    /// There was a jump. From then on the video may be opened for it.
    due: Option<Duration>,
    /// How far ahead the jumps lead from the place that the decoder is on the way
    /// to since it was opened.
    ahead_ms: f64,
}

impl Aim {
    /// Whether the song or the gap has jumped since the last frame.
    fn jumps(&mut self, at_ms: f64, gap_ms: f64, now: Duration) -> bool {
        /// More than this between two frames is another take, or a pause of the
        /// screen. A shorter way is over before a video could be opened for it.
        const FRAME_MS: f64 = 250.0;
        let Some((last_ms, last_gap_ms)) = self.last.replace((at_ms, gap_ms)) else {
            self.due = Some(now);
            return true;
        };
        let elsewhere = (at_ms - last_ms).abs() > FRAME_MS;
        let shifted = gap_ms != last_gap_ms;
        if elsewhere {
            self.due = Some(now);
            self.ahead_ms += at_ms - last_ms;
        }
        if shifted {
            self.due = Some(now + SETTLED);
            self.ahead_ms += gap_ms - last_gap_ms;
        }
        elsewhere || shifted
    }

    /// `reach` is what an open video says, and `None` while it is being opened.
    fn step(&mut self, reach: Option<Reach>, now: Duration) -> Step {
        let Some(due) = self.due else {
            return Step::Show;
        };
        // Behind the keyframe where it began the decoder can have a long way to go.
        // Opened again it would begin there once more, and with one press after the
        // other it would never arrive.
        let on_the_way = self.ahead_ms <= WindowConfig::default().lookahead_ms;
        match reach {
            // Not over yet: an empty window can still begin behind the place.
            Some(Reach::Soon) | None => Step::Show,
            Some(Reach::Far) if on_the_way => Step::Show,
            Some(Reach::Far | Reach::Gone) if now < due => Step::Hold,
            Some(Reach::Far | Reach::Gone) => {
                (self.due, self.ahead_ms) = (None, 0.0);
                Step::Open
            }
            Some(Reach::Here) => {
                (self.due, self.ahead_ms) = (None, 0.0);
                Step::Show
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Film {
    /// Where the song is.
    folder: PathBuf,
    /// What the chart calls the video that is shown. Reading the chart again can
    /// change that, and so can undo.
    name: String,
    pub slot: Option<Slot>,
    aim: Aim,
    pub picture: Picture,
    layer: Option<Layer>,
    /// The first picture came then.
    since: Duration,
    /// How often the video was opened.
    #[cfg(test)]
    pub opened: usize,
}

impl Film {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            ..Self::default()
        }
    }

    /// Only to be drawn.
    #[cfg(test)]
    pub fn show(&mut self, frame: rsing_video::VideoFrame) {
        let frame = Arc::new(frame);
        self.layer = Some(Layer { frame, alpha: 1.0 });
    }

    /// The picture of this frame.
    pub fn layer(&self) -> Option<&Layer> {
        self.layer.as_ref()
    }

    /// The worker frees the pictures and ends the decoder.
    fn close(&mut self) {
        (self.slot, self.layer) = (None, None);
        (self.aim, self.picture) = Default::default();
    }

    /// Once per frame, after the cursor has followed the sound. It never waits:
    /// a worker opens and closes the video.
    pub fn follow(
        &mut self,
        editor: &mut Editor,
        clock: &Arc<SongClock>,
        videos: &Videos,
        picture_offset_ms: i64,
        now: Duration,
    ) {
        let playing = editor.playing().filter(|playing| playing.video());
        let (Some(playing), Some(name)) = (playing, editor.doc().video()) else {
            return self.close();
        };
        if self.name != name {
            self.close();
            self.name = name.to_string();
        }
        // The decoder follows the clock alone, so its gap needs the offset that the
        // cursor has already.
        let offset_ms = picture_offset_ms as f64;
        let gap_ms = 1000.0 * editor.doc().video_gap() + offset_ms;
        // The cursor gets the offset with the first sound. The picture waits for it
        // where it will be then, or it would jump.
        let at_ms = (playing.at_ms() - offset_ms).max(playing.take().from_ms);
        if self.aim.jumps(at_ms, gap_ms, now) {
            self.picture.skip(at_ms);
        }
        let opening = self.slot.as_mut().is_some_and(Slot::opening);
        let reach = match self.slot.as_mut().map(Slot::ready) {
            None => Some(Reach::Gone),
            Some(None) if opening => None,
            Some(None) => {
                editor.video_failed();
                return self.close();
            }
            Some(Some(video)) if video.is_broken() => {
                editor.video_failed();
                return self.close();
            }
            Some(Some(video)) => {
                video.set_video_gap_ms(gap_ms);
                Some(video.reach(at_ms))
            }
        };
        let step = self.aim.step(reach, now);
        if step == Step::Open {
            // The old one goes first, or both would fill their windows.
            self.slot = None;
            let (folder, name) = (self.folder.clone(), self.name.clone());
            self.slot = Some(videos.open_named(folder, name, clock.clone(), gap_ms, at_ms));
            self.picture.skip(at_ms);
            #[cfg(test)]
            {
                self.opened += 1;
            }
        }
        let layer = match step {
            Step::Hold => self.picture.last(),
            _ => self.picture.layer(&mut self.slot, at_ms),
        };
        if self.layer.is_none() {
            self.since = now;
        }
        self.layer = layer.map(|layer| {
            let shown = (now - self.since).as_secs_f32() / FADE.as_secs_f32();
            let fade = if rsing_ui::motion::policy().reduced() {
                1.0
            } else {
                shown.min(1.0)
            };
            let alpha = layer.alpha * fade;
            Layer { alpha, ..layer }
        });
    }
}

/// The picture of the video in its place on the screen.
pub(crate) struct Window {
    pub layer: Layer,
    pub place: VideoPlace,
}

impl Window {
    /// Draw `list` with the video between its two parts.
    pub fn render(
        &self,
        mut list: DrawList,
        renderer: &mut Renderer,
        text: &mut TextRenderer,
        videos: &mut VideoRenderer,
        target: &rsing_render::Target<'_>,
    ) {
        let items = list.items.split_off(self.place.above);
        renderer.render(&mut text.atlas, target, None, &list);
        let Rect { x, y, w, h } = self.place.rect;
        let Layer { frame, alpha } = &self.layer;
        videos.draw_cover_alpha(renderer.gpu(), target, frame, [x, y, w, h], *alpha);
        renderer.render(&mut text.atlas, target, None, &DrawList { items });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Reach::{Far, Gone, Here, Soon};

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn each_jump_opens_the_video_at_most_once() {
        let mut aim = Aim::default();
        assert!(aim.jumps(1_000.0, 0.0, ms(0)));
        assert_eq!(aim.step(Some(Gone), ms(0)), Step::Open);
        assert_eq!(aim.step(None, ms(16)), Step::Show);
        // The file has no picture for this place. It never will.
        for now in (32..5_000).step_by(16) {
            assert!(!aim.jumps(1_000.0 + now as f64, 0.0, ms(now)));
            assert_eq!(aim.step(Some(Gone), ms(now)), Step::Show);
        }
        // Another take, or a screen that was not drawn for a while.
        for at_ms in [1_000.0, 9_000.0] {
            assert!(aim.jumps(at_ms, 0.0, ms(6_000)));
            assert_eq!(aim.step(Some(Gone), ms(6_000)), Step::Open);
        }
        assert!(aim.jumps(1_000.0, 0.0, ms(7_000)));
        assert_eq!(aim.step(Some(Here), ms(7_000)), Step::Show);
        assert_eq!(aim.step(Some(Gone), ms(7_016)), Step::Show);
    }

    #[test]
    fn a_gap_has_to_settle_before_the_video_is_opened_for_it() {
        let mut aim = Aim::default();
        aim.jumps(0.0, 0.0, ms(0));
        aim.step(Some(Here), ms(0));
        // A held key.
        for press in 1..=8 {
            let now = ms(125 * press);
            assert!(aim.jumps(0.0, -1_000.0 * press as f64, now));
            for later in [0, 60, 124] {
                assert_eq!(aim.step(Some(Gone), now + ms(later)), Step::Hold);
            }
        }
        let last = ms(1_000);
        assert!(!aim.jumps(0.0, -8_000.0, last + SETTLED));
        // The decoder may still get there by itself, and opening takes its time.
        for reach in [Some(Soon), None] {
            assert_eq!(aim.step(reach, last + SETTLED), Step::Show);
        }
        assert_eq!(aim.step(Some(Gone), last + SETTLED), Step::Open);
        assert_eq!(aim.step(Some(Gone), last + 2 * SETTLED), Step::Show);
    }

    /// Opened again it would begin at the same keyframe as before.
    #[test]
    fn a_decoder_on_its_way_is_not_sent_back_to_its_start() {
        let mut aim = Aim::default();
        aim.jumps(0.0, 0.0, ms(0));
        assert_eq!(aim.step(Some(Gone), ms(0)), Step::Open);
        // A slow computer: the song goes on for longer than the decoder looks
        // ahead, and the player presses a key now and then.
        let frames = (16..20_000).step_by(16);
        for now in frames {
            let gap_ms = (now / 500 * 10) as f64;
            aim.jumps(now as f64, gap_ms, ms(now));
            assert_eq!(aim.step(Some(Far), ms(now)), Step::Show, "{now}");
        }
        // One second after the other leads to a place that it had not in mind.
        let begin = ms(20_000);
        let gap_ms = 390.0;
        for press in 1..=5 {
            let now = begin + SETTLED * press;
            aim.jumps(20_000.0, gap_ms + 1_000.0 * f64::from(press), now);
            let last = if press < 5 { Step::Show } else { Step::Hold };
            assert_eq!(aim.step(Some(Far), now), last, "{press}");
        }
        assert_eq!(aim.step(Some(Far), begin + 6 * SETTLED), Step::Open);
        // From there on it is on the way again, and also from where it arrived.
        for reach in [Some(Far), Some(Here), Some(Far)] {
            aim.jumps(20_000.0, gap_ms + 9_000.0, begin + 7 * SETTLED);
            aim.jumps(20_000.0, gap_ms + 5_000.0, begin + 7 * SETTLED);
            assert_eq!(aim.step(reach, begin + 9 * SETTLED), Step::Show);
        }
    }
}
