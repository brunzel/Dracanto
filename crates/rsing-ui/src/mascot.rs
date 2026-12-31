//! Screen-edge reactions with read-only audio phase and game events.
//! Presentation timers never advance song time.
use crate::stage_layout::StageLayout;
use crate::{AppState, MAX_PLAYERS};
use rsing_render::scene3d::MASCOT_FLOOR;
use rsing_render::{draw_icon, DrawList, Rect, ACCENT, GOLD, SCRIM, TEXT_MUTED};
use std::f32::consts::PI;

/// How far he turns toward the audience, in radians from a pure side view:
/// both eyes and the singing mouth stay visible while he performs, and a little
/// less while he walks, flies or breathes fire along the screen.
const PERFORMING: f32 = 0.8;
const TRAVELING: f32 = 0.55;

/// Orbit angle for facing left (0) to right (1), always turning past the viewer.
fn facing(right: f32, toward_viewer: f32) -> f32 {
    -(toward_viewer + (PI - 2. * toward_viewer) * right)
}

/// The double-wide mascot rect that puts his feet at `x`, `floor`.
/// He is about 0.7 `size` tall; the rest is headroom for jumps and flames.
fn standing(x: f32, floor: f32, size: f32) -> Rect {
    Rect::new(x - size, floor - size * MASCOT_FLOOR, size * 2., size)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Antic {
    FlyBy,
    WalkBy,
    Toast,
    Swoop,
    Bob,
    Count,
    Jump,
    Bow,
    Nod,
    Peek,
    Stumble,
    Sneeze,
    Chase,
    Sleep,
    Wake,
    Guitar,
    Lap,
    /// He hangs his head and asks to stay.
    Sad,
}

impl Antic {
    pub fn duration(self) -> f32 {
        match self {
            Self::Bob | Self::Lap => 8.,
            Self::Count => 3.,
            Self::Jump => 2.4,
            Self::Bow => 3.4,
            Self::Nod | Self::Wake => 2.4,
            Self::Peek | Self::Sneeze | Self::Chase | Self::Guitar => 6.,
            Self::Sleep | Self::Sad => f32::INFINITY,
            Self::Stumble => 9.,
            _ => 10.,
        }
    }
}

/// Read-only game observations. Preview phase comes exclusively from audio output.
#[derive(Clone, Copy, Debug, Default)]
pub struct Context {
    pub preview_phase: Option<f32>,
    pub countdown_elapsed: Option<f32>,
    pub result_score: Option<i64>,
    pub results_ready: bool,
    pub profile_confirmation: Option<u64>,
    pub motion_mode: rsing_library::MotionMode,
    /// The final standings of a contest are shown, and somebody has won it.
    pub contest_won: bool,
    pub streak: Option<(usize, usize)>,
    /// Singers of the song that is counted in or sung (0 on other screens).
    pub players: usize,
    pub song: SongMood,
    /// Where he may be.
    pub place: rsing_library::CantiPlace,
}

/// What the running song offers the mascot.
#[derive(Clone, Copy, Debug, Default)]
pub struct SongMood {
    /// Position in the beat while the chorus or a long rest is playing.
    pub beat: Option<f32>,
    /// Seconds until the next line, during a long rest.
    pub rest_left: Option<f32>,
    /// Mean form of the group, 0 to 1.
    pub heat: f32,
    /// The chosen view shows only what the singer needs.
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Visit {
    pub antic: Antic,
    pub time: f32,
    pub from_right: bool,
}

pub struct Mascot {
    screen: Option<AppState>,
    pub visit: Option<Visit>,
    wait: f32,
    seed: u64,
    sequence: u32,
    inactive: f32,
    result_step: u8,
    profile_seen: Option<u64>,
    profile_cooldown: f32,
    last_streak: [Option<usize>; MAX_PLAYERS],
    song: SongMood,
    rested: bool,
    glowing: bool,
    reaction_cooldown: f32,
    synchronized: Option<f32>,
    reduced: bool,
    preview_phase: Option<f32>,
    players: usize,
    place: rsing_library::CantiPlace,
    glad: bool,
}

thread_local! { static GONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Whether he is switched off altogether: then no sentence names him either.
pub fn gone() -> bool {
    GONE.with(|gone| gone.get())
}

/// Published once per frame, before the screen is drawn.
pub fn set_gone(gone: bool) {
    GONE.with(|cell| cell.set(gone));
}

/// The line under the name of the game.
pub fn tagline() -> &'static str {
    crate::i18n::tr(if gone() {
        "The song brings the fire. You bring the voice."
    } else {
        "Canti brings the fire. You bring the voice."
    })
}

/// The line above the main menu.
pub fn greeting() -> &'static str {
    crate::i18n::tr(if gone() {
        "The microphone is ready. Are you?"
    } else {
        "Canti is ready. Are you?"
    })
}

/// Screens where Canti has a permanent place instead of only visiting.
/// Visits there stay on his spot (no entrances from the screen edge).
/// Gameplay is not one of them: one or two singers leave him room at
/// [`stage_spot`], with more he only shows brief streak reactions above the
/// sheet, because lyric lines may use almost the full width.
pub fn resident(screen: AppState) -> bool {
    matches!(
        screen,
        AppState::MainMenu
            | AppState::SingMenu
            | AppState::PartyMenu
            | AppState::ConfirmQuit
            | AppState::ConfirmCopy
            | AppState::SongSelect
    )
}

/// Free areas between the controls of the setup pages and above the cards of the
/// modes: his size, the floor under his feet and where he stands. He comes and goes
/// at the right edge there, because every way across the page leads over a control.
fn setup_spot(screen: AppState, w: f32, h: f32) -> Option<[f32; 3]> {
    let s = crate::viewport_scale(w, h);
    let x = |x: f32| w / 2. + (x - 640.) * s;
    match screen {
        // On the edge of the last card.
        AppState::SingMenu | AppState::PartyMenu => {
            Some([150. * s, crate::mode_cards::CARDS_TOP * s, x(1096.)])
        }
        // Between the singers and the button row.
        AppState::PlayerSelect => Some([206. * s, 600. * s, x(1060.)]),
        AppState::ChallengeSetup => Some([138. * s, 611. * s, x(1100.)]),
        // Below the options, beside the button back.
        AppState::Medley => Some([112. * s, 704. * s, x(1100.)]),
        // On the edge of the pitch card, beside the players.
        AppState::PitchTest => Some([150. * s, h * 0.2, x(1120.)]),
        _ => None,
    }
}

/// With one or two singers there is room beside the score cards: Canti stands
/// there with his microphone on the edge of the note sheet, facing the cards.
pub fn stage_spot(players: usize, w: f32, h: f32) -> rsing_render::Rect {
    let layout = StageLayout::new(players.clamp(1, 2), false, w, h);
    let size = 124. * layout.scale;
    let x = (layout.cards_left() - size * 0.62).max(size);
    standing(x, layout.sheet_panel().y, size)
}

/// During the count-in he stands between the title and the singers. `handover`
/// takes him to his place on the stage if he `stays`, or away: many singers or
/// a quieter view leave no room for him.
fn counting_spot(players: usize, stays: bool, handover: f32, w: f32, h: f32) -> (Rect, f32) {
    let size = 186. * crate::sheet::viewport_scale(w, h);
    let (x, floor) = crate::count_in::canti(players, w, h);
    let from = standing(x, floor, size);
    let to = if stays {
        stage_spot(players, w, h)
    } else {
        standing(x, floor, size * 0.01)
    };
    let u = handover * handover * (3. - 2. * handover);
    let mix = |a: f32, b: f32| a + (b - a) * u;
    let rect = Rect::new(
        mix(from.x, to.x),
        mix(from.y, to.y),
        mix(from.w, to.w),
        mix(from.h, to.h),
    );
    (rect, facing(u, PERFORMING))
}

impl Mascot {
    pub fn new(seed: u64) -> Self {
        Self {
            screen: None,
            visit: None,
            wait: 0.,
            seed,
            sequence: seed as u32 % 9,
            inactive: 0.,
            result_step: 0,
            profile_seen: None,
            profile_cooldown: 0.,
            last_streak: [None; MAX_PLAYERS],
            song: SongMood::default(),
            rested: false,
            glowing: false,
            reaction_cooldown: 0.,
            synchronized: None,
            reduced: false,
            preview_phase: None,
            players: 0,
            place: Default::default(),
            glad: false,
        }
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.seed >> 40) as f32 / (1u32 << 24) as f32
    }

    pub fn activity(&mut self) {
        self.inactive = 0.;
        if self.visit.is_some_and(|v| v.antic == Antic::Sleep) {
            self.start(Antic::Wake);
        }
    }

    /// He may stay or come back: on the next frame he jumps for joy.
    pub fn rejoice(&mut self) {
        self.glad = true;
    }

    fn start(&mut self, antic: Antic) {
        self.visit = Some(Visit {
            antic,
            time: 0.,
            from_right: true,
        });
    }

    /// On the edge of his own dialog, a little turned to its buttons. Reduced
    /// motion holds the moment in which he looks up.
    fn asking(&self, w: f32, h: f32) -> MascotFrame {
        let time = self.visit.map_or(1., |v| (v.time / 0.35).min(1.));
        let s = crate::viewport_scale(w, h);
        let size = 270. * s * (1. - (1. - time).powi(3)).max(0.01);
        let mut frame = Visit {
            antic: Antic::Sad,
            time: 0.,
            from_right: true,
        }
        .expression_frame(AppState::ConfirmCanti, w, h);
        let edge = h / 2. - crate::menu::DIALOG_HEIGHT / 2. * s;
        frame.rect = standing(w / 2., edge, size);
        frame.yaw = facing(0.35, PERFORMING);
        frame.sample_time = self.reduced.then_some(2.6);
        frame
    }

    pub fn tick(&mut self, screen: AppState, dt: f32, suspended: bool) {
        self.tick_context(screen, dt, suspended, Context::default());
    }

    pub fn tick_context(&mut self, screen: AppState, dt: f32, suspended: bool, context: Context) {
        self.reduced = context.motion_mode == rsing_library::MotionMode::Reduced;
        self.preview_phase = context.preview_phase;
        self.players = context.players;
        self.song = context.song;
        self.place = context.place;
        let glad = std::mem::take(&mut self.glad);
        let entered = self.screen != Some(screen);
        if entered {
            let same_session = matches!(
                self.screen,
                Some(AppState::Gameplay | AppState::ConfirmExit)
            ) && matches!(screen, AppState::Gameplay | AppState::ConfirmExit);
            self.screen = Some(screen);
            let waking = self.visit.is_some_and(|v| v.antic == Antic::Wake);
            self.visit = None;
            self.wait = 2. + self.random() * 3.;
            self.inactive = 0.;
            self.result_step = 0;
            if !same_session {
                self.last_streak = [None; MAX_PLAYERS];
                self.reaction_cooldown = 0.;
                (self.rested, self.glowing) = (false, false);
            }
            if screen == AppState::ConfirmCanti {
                self.start(Antic::Sad);
            } else if waking && screen != AppState::Gameplay {
                self.start(Antic::Wake);
            } else if screen.is_menu() {
                self.start(Antic::Peek);
            }
        }
        if glad {
            self.start(Antic::Jump);
        }
        if context.motion_mode == rsing_library::MotionMode::Reduced
            && screen != AppState::ModelTest
        {
            self.visit = None;
            self.synchronized = None;
            self.result_step = 2;
            if let Some((player, note)) = context.streak.filter(|(p, _)| *p < MAX_PLAYERS) {
                self.last_streak[player] = Some(note);
            }
            if context.profile_confirmation.is_some() {
                self.profile_seen = context.profile_confirmation;
            }
            self.wait = 16.;
            return;
        }
        if screen == AppState::ModelTest || suspended || !dt.is_finite() {
            return;
        }
        let dt = dt.clamp(0., 0.1);
        self.synchronized = None;
        self.inactive += dt;
        self.profile_cooldown = (self.profile_cooldown - dt).max(0.);
        self.reaction_cooldown = (self.reaction_cooldown - dt).max(0.);
        if screen == AppState::Countdown {
            let time = context.countdown_elapsed.unwrap_or(0.).clamp(0., 3.);
            self.visit = Some(Visit {
                antic: Antic::Count,
                time,
                from_right: true,
            });
            self.synchronized = Some(time);
            return;
        }
        if let Some(visit) = &mut self.visit {
            visit.time = (visit.time + dt).min(60.);
            if visit.time >= visit.antic.duration() {
                self.visit = None;
                self.wait = 16. + self.random() * 22.;
            }
        }
        if screen == AppState::Results
            && context.results_ready
            && self.visit.is_none()
            && self.result_step < 2
        {
            let antic = if self.result_step == 0 {
                if context.result_score.unwrap_or(0) >= 8000 {
                    Antic::Jump
                } else {
                    Antic::Nod
                }
            } else {
                Antic::Bow
            };
            self.result_step += 1;
            self.start(antic);
        }
        if context.contest_won && self.result_step == 0 {
            self.result_step = 1;
            self.start(Antic::Lap);
        }
        if screen == AppState::Gameplay {
            if let Some((player, note)) = context.streak.filter(|(p, _)| *p < MAX_PLAYERS) {
                if self.last_streak[player] != Some(note) {
                    self.last_streak[player] = Some(note);
                    if self.reaction_cooldown <= 0. {
                        self.start(Antic::Jump);
                        self.reaction_cooldown = 8.;
                    }
                }
            }
            if (1..=2).contains(&self.players) {
                self.live_the_song();
            }
            // Only small positive reactions while singing; no random mishaps.
            return;
        }
        if matches!(
            screen,
            AppState::PlayerSelect | AppState::ChallengeSetup | AppState::Medley
        ) {
            if let Some(id) = context.profile_confirmation {
                if self.profile_seen != Some(id) {
                    self.profile_seen = Some(id);
                    if self.profile_cooldown <= 0. {
                        self.start(Antic::Nod);
                        self.profile_cooldown = 4.;
                    }
                }
            }
        }
        // The staged result sequence owns this screen; no ambient cue competes.
        if screen == AppState::Results {
            return;
        }
        let quiet = matches!(
            screen,
            AppState::MainMenu
                | AppState::SingMenu
                | AppState::PartyMenu
                | AppState::Settings
                | AppState::PlayerSelect
                | AppState::ChallengeSetup
                | AppState::Stats
                | AppState::Profiles
                | AppState::Medley
        );
        if quiet && self.inactive >= 45. {
            if !self.visit.is_some_and(|v| v.antic == Antic::Sleep) {
                self.start(Antic::Sleep);
            }
            return;
        }
        if self.visit.is_some_and(|v| v.antic == Antic::Bob) {
            if let Some(phase) = context.preview_phase {
                self.synchronized = Some(phase);
            } else {
                self.visit = None;
                self.wait = 2.;
            }
        }
        if self.visit.is_none() {
            self.wait -= dt;
            if self.wait <= 0. {
                let at_setup = setup_spot(screen, 1., 1.).is_some();
                let choices: &[Antic] = if resident(screen) {
                    // On his own spot: only in-place antics.
                    &[Antic::Sneeze, Antic::Chase, Antic::Guitar, Antic::Peek]
                } else if at_setup {
                    &[
                        Antic::Toast,
                        Antic::Stumble,
                        Antic::Sneeze,
                        Antic::Chase,
                        Antic::Guitar,
                        Antic::Peek,
                    ]
                } else {
                    &[
                        Antic::FlyBy,
                        Antic::Toast,
                        Antic::WalkBy,
                        Antic::Swoop,
                        Antic::Stumble,
                        Antic::Sneeze,
                        Antic::Chase,
                        Antic::Guitar,
                        Antic::Peek,
                    ]
                };
                let antic = if context.preview_phase.is_some() {
                    self.synchronized = context.preview_phase;
                    Antic::Bob
                } else {
                    let antic = choices[self.sequence as usize % choices.len()];
                    self.sequence = self.sequence.wrapping_add(1);
                    antic
                };
                self.start(antic);
                // On his own spot he keeps facing the menu instead of turning.
                let right = self.random() > 0.5 || resident(screen) || at_setup;
                self.visit.as_mut().unwrap().from_right = right;
            }
        }
    }

    /// A solo in the long rests, and one jump when the whole stage glows.
    fn live_the_song(&mut self) {
        let solo = Antic::Guitar.duration();
        match self.song.rest_left {
            None => {
                self.rested = false;
                if self.visit.is_some_and(|v| v.antic == Antic::Guitar) {
                    self.visit = None;
                }
            }
            Some(left) if !self.rested && self.visit.is_none() && left > solo + 0.5 => {
                self.rested = true;
                self.start(Antic::Guitar);
            }
            Some(_) => {}
        }
        if self.song.heat < 0.6 {
            self.glowing = false;
        } else if self.song.heat > 0.85 && !self.glowing {
            self.glowing = true;
            if self.visit.is_none() && self.reaction_cooldown <= 0. {
                self.start(Antic::Jump);
                self.reaction_cooldown = 8.;
            }
        }
    }

    pub fn frame(&self, w: f32, h: f32) -> Option<MascotFrame> {
        use rsing_library::CantiPlace;
        let screen = self.screen?;
        let singing = matches!(
            screen,
            AppState::Countdown | AppState::Gameplay | AppState::ConfirmExit
        );
        if self.place == CantiPlace::Nowhere || self.place == CantiPlace::NotSinging && singing {
            return None;
        }
        if screen == AppState::ConfirmCanti {
            return Some(self.asking(w, h));
        }
        if screen == AppState::Gameplay && self.song.hidden {
            return None;
        }
        if let Some(visit) = self.visit {
            let mut frame = visit.frame(screen, w, h);
            frame.sample_time = self.synchronized;
            if screen == AppState::Gameplay && (1..=2).contains(&self.players) {
                // Streak jumps happen on his stage spot beside the singers.
                frame.rect = stage_spot(self.players, w, h);
                frame.yaw = facing(1., PERFORMING);
            }
            if screen == AppState::Countdown {
                let left = 1. - ((3. - visit.time) / 0.3).clamp(0., 1.);
                let stays = (1..=2).contains(&self.players) && !self.song.hidden;
                (frame.rect, frame.yaw) = counting_spot(self.players, stays, left, w, h);
            }
            return Some(frame);
        }
        let stage = screen == AppState::Gameplay && (1..=2).contains(&self.players);
        if !resident(screen) && !stage {
            return None;
        }
        // Resting on his spot: bob to the preview when one plays, otherwise
        // idle (breathing and blinking). Reduced motion holds one still pose.
        let mut frame = Visit {
            antic: Antic::Bob,
            time: 0.,
            from_right: true,
        }
        .expression_frame(screen, w, h);
        let beat = if stage {
            self.song.beat
        } else {
            self.preview_phase
        };
        let bob = beat.is_some() && !self.reduced;
        frame.clip = if bob { "bob" } else { "idle" };
        frame.sample_time = if self.reduced {
            Some(0.)
        } else if bob {
            beat
        } else {
            None
        };
        if stage {
            frame.rect = stage_spot(self.players, w, h);
            frame.yaw = facing(1., PERFORMING);
        }
        Some(frame)
    }
}

pub struct MascotFrame {
    pub rect: Rect,
    pub yaw: f32,
    pub clip: &'static str,
    pub prop: [f32; 2],
    pub scorch: f32,
    pub smoke_age: f32,
    pub prop_alpha: f32,
    pub icon: &'static str,
    pub scale: f32,
    pub sample_time: Option<f32>,
}

impl Visit {
    pub fn frame(self, screen: AppState, w: f32, h: f32) -> MascotFrame {
        if !matches!(
            self.antic,
            Antic::FlyBy | Antic::WalkBy | Antic::Toast | Antic::Swoop
        ) {
            return self.expression_frame(screen, w, h);
        }
        let s = (w / 1280.).min(h / 720.).max(0.001);
        let performance = matches!(screen, AppState::Gameplay | AppState::ConfirmExit);
        let spacious = matches!(
            screen,
            AppState::MainMenu | AppState::Splash | AppState::ConfirmQuit | AppState::ConfirmCopy
        );
        let settings = screen == AppState::Settings;
        let menu_stage = matches!(
            screen,
            AppState::MainMenu | AppState::ConfirmQuit | AppState::ConfirmCopy
        );
        let stats = screen == AppState::Stats;
        let size = if performance {
            76.
        } else if stats {
            66.
        } else if settings {
            110.
        } else if spacious {
            300.
        } else if screen == AppState::SongSelect {
            170.
        } else {
            96.
        } * s;
        // Where his feet (or, in flight, their shadow line) are.
        let floor = if performance {
            // Fly-bys sway by 0.15 `size` and still never touch the notes.
            StageLayout::new(1, false, w, h).sheet_panel().y - 6. * s
        } else if stats {
            h - 38. * s
        } else if settings {
            h * 0.87 + 29. * s
        } else if menu_stage {
            // In front of the lower disco ball (starlight::screen_decoration:
            // center 0.76w/0.45h, radius 175 * scale), in any aspect ratio.
            h * 0.45 + 196. * crate::viewport_scale(w, h)
        } else if spacious {
            h * 0.66 + 56. * s
        } else if screen == AppState::SongSelect {
            // Beside the title block, clear of the cover ring and the preview.
            h * 0.78 + 32. * s
        } else {
            h - 75. * s
        };
        let anchor = if stats {
            w * 0.5
        } else if screen == AppState::SongSelect {
            w * 0.17
        } else if settings {
            w * 0.93
        } else if menu_stage {
            w * 0.76 + 175. * crate::viewport_scale(w, h) * 0.25
        } else if spacious {
            w * 0.80
        } else {
            w * 0.76
        };
        let (size, floor, anchor) = match setup_spot(screen, w, h) {
            Some([size, floor, x]) => (size, floor, x),
            None => (size, floor, anchor),
        };
        let right = settings || self.from_right;
        let entry = if right { w + size } else { -size };
        let exit = if right { -size } else { w + size };
        let prank = matches!(self.antic, Antic::Toast | Antic::Swoop);
        let flying = matches!(self.antic, Antic::FlyBy | Antic::Swoop);
        let t = self.time;
        let (x, clip, rise) = if !prank {
            let u = t / 10.;
            (
                entry + (exit - entry) * u,
                if flying { "fly" } else { "walk" },
                if flying {
                    (u * std::f32::consts::TAU).sin() * size * 0.15
                } else {
                    0.
                },
            )
        } else if t < 2.5 {
            let u = t / 2.5;
            let eased = 1. - (1. - u).powi(2);
            (
                entry + (anchor - entry) * eased,
                if flying { "fly" } else { "walk" },
                if flying { -(1. - u) * size * 0.65 } else { 0. },
            )
        } else if t < 5.4 {
            (anchor, "fire", 0.)
        } else if t < 6.5 {
            (anchor, "idle", 0.)
        } else {
            let u = (t - 6.5) / 3.5;
            (
                anchor + (entry - anchor) * u * u,
                if flying { "fly" } else { "walk" },
                if flying { -u * size * 0.65 } else { 0. },
            )
        };
        // Pranksters retreat toward their entry edge, turning after the guilty pause.
        let turn = if prank {
            ((t - 6.15) / 0.35).clamp(0., 1.)
        } else {
            0.
        };
        let turn = turn * turn * (3. - 2. * turn);
        let yaw = facing(if right { turn } else { 1. - turn }, TRAVELING);
        let dir = if right { -1. } else { 1. };
        MascotFrame {
            rect: standing(x, floor + rise, size),
            yaw,
            clip,
            prop: [anchor + dir * size * 0.5, floor - size * 0.38],
            scorch: if prank {
                ((t - 3.65) / 0.55).clamp(0., 1.)
            } else {
                0.
            },
            smoke_age: (t - 3.65).max(0.),
            prop_alpha: if prank {
                (t / 0.5).min(1.) * ((10. - t) / 2.).clamp(0., 1.)
            } else {
                0.
            },
            icon: match screen {
                AppState::Settings | AppState::ModelTest => "gear",
                AppState::PitchTest
                | AppState::PlayerSelect
                | AppState::Profiles
                | AppState::ChallengeSetup => "mic",
                AppState::SongSelect | AppState::Medley | AppState::ChallengeRound => "disc",
                AppState::Stats
                | AppState::Results
                | AppState::ChallengeTable
                | AppState::Party
                | AppState::ConfirmPartyExit
                | AppState::ConfirmChallengeExit => "trophy",
                _ => "star",
            },
            scale: size / 160.,
            sample_time: None,
        }
    }
}

impl Visit {
    fn expression_frame(self, screen: AppState, w: f32, h: f32) -> MascotFrame {
        let mut frame = Visit {
            antic: Antic::Toast,
            time: 6.,
            ..self
        }
        .frame(screen, w, h);
        frame.prop_alpha = 0.;
        frame.scorch = 0.;
        if self.antic != Antic::Stumble {
            let left = screen == AppState::Settings || self.from_right;
            frame.yaw = facing(if left { 0. } else { 1. }, PERFORMING);
        }
        if screen == AppState::Results {
            // Keep the score cards of all players and the centered next-song button clear.
            let s = crate::viewport_scale(w, h);
            frame.rect = Rect::new(w * 0.91 - 76. * s, h - 78. * s, 152. * s, 76. * s);
        }
        frame.clip = match self.antic {
            Antic::Bob => "bob",
            Antic::Count => "count",
            Antic::Jump => "jump",
            Antic::Bow => "bow",
            Antic::Nod => "nod",
            Antic::Peek => "peek",
            Antic::Stumble => "stumble",
            Antic::Sneeze => "sneeze",
            Antic::Chase => "chase",
            Antic::Sleep => "sleep",
            Antic::Wake => "wake",
            Antic::Guitar => "guitar",
            Antic::Lap => "lap",
            Antic::Sad => "sad",
            _ => unreachable!(),
        };
        let t = self.time;
        let size = frame.rect.h;
        if self.antic == Antic::Count {
            frame.sample_time = Some(t.clamp(0., 3.));
        }
        let anchor = frame.rect.x;
        // Peeking starts with half the face past the edge, stumbling outside it.
        let hidden = if self.antic == Antic::Peek { 0.05 } else { 0.4 };
        let edge = if self.from_right {
            w - size * (1. - hidden)
        } else {
            -size * (1. + hidden)
        };
        if resident(screen) {
            // His own spot: every expression plays in place, facing the content
            // (left toward the menu, right toward the song on the carousel).
            if screen == AppState::SongSelect {
                frame.yaw = facing(1., PERFORMING);
            }
        } else if self.antic == Antic::Peek {
            // Only the head initially peeks past the edge; wave once safely inside.
            let u = if t < 1. {
                (t / 1.).clamp(0., 1.)
            } else if t < 4.5 {
                1.
            } else {
                ((6. - t) / 1.5).clamp(0., 1.)
            };
            let u = u * u * (3. - 2. * u);
            frame.rect.x = edge + (anchor - edge) * u;
        } else if self.antic == Antic::Stumble {
            if t < 2. {
                frame.clip = "walk";
                frame.rect.x = edge + (anchor - edge) * (t / 2.);
            } else if t >= 5.2 {
                frame.clip = "walk";
                frame.rect.x = anchor + (edge - anchor) * ((t - 5.2) / 3.8);
                let turn = ((t - 5.2) / 0.4).clamp(0., 1.);
                let turn = turn * turn * (3. - 2. * turn);
                frame.yaw = facing(if self.from_right { turn } else { 1. - turn }, TRAVELING);
            }
        } else if self.antic == Antic::Lap {
            // Circle in the empty upper-right header, clear of standings and buttons.
            let s = crate::viewport_scale(w, h);
            let size = 88. * s;
            let phase = t / 8. * std::f32::consts::TAU;
            frame.rect = Rect::new(
                w * 0.72 - size + w * 0.18 * phase.cos(),
                (8. + 8. * phase.sin()) * s,
                size * 2.,
                size,
            );
            frame.yaw = facing((1. - (phase.sin() * 5.).tanh()) * 0.5, TRAVELING);
        }
        frame
    }
}

impl MascotFrame {
    /// A loose stage ornament is singed, sheds sparks, then leaves a fading soot mark.
    pub fn draw_props(&self, list: &mut DrawList) {
        if !matches!(self.clip, "fly" | "lap") {
            let size = self.rect.h;
            list.ellipse(
                self.rect.x + size * 0.75,
                self.rect.y + size * (MASCOT_FLOOR - 0.028),
                size * 0.52,
                size * 0.055,
                SCRIM.with_alpha(0.22),
            );
        }
        let a = self.prop_alpha;
        if a <= 0. {
            return;
        }
        let s = self.scale;
        let [x, y] = self.prop;
        let burn = self.scorch;
        let shake =
            (self.smoke_age * 32.).sin() * burn * (1. - (self.smoke_age / 2.).min(1.)) * 3. * s;
        list.soft_light(
            x - 24. * s,
            y - 18. * s,
            48. * s,
            36. * s,
            GOLD.with_alpha(a * burn * (1. - burn) * 0.6),
        );
        draw_icon(
            list,
            self.icon,
            Rect::new(x - 12. * s + shake, y - 12. * s, 24. * s, 24. * s),
            GOLD.lerp(SCRIM, burn * 0.9).with_alpha(a),
        );
        if burn > 0. {
            list.ellipse(
                x - 19. * s,
                y + 12. * s,
                38. * s,
                9. * s,
                SCRIM.with_alpha(0.48 * a * burn),
            );
            for i in 0..7 {
                let phase = (self.smoke_age * 0.6 + i as f32 / 7.).fract();
                let drift = ((i as f32 * 2.4).sin() + phase) * 13. * s;
                let d = (5. + phase * 14.) * s;
                list.soft_light(
                    x + drift - d / 2.,
                    y - phase * 48. * s,
                    d,
                    d,
                    TEXT_MUTED.with_alpha(a * burn * (1. - phase) * 0.32),
                );
                if self.smoke_age < 1.5 {
                    list.circle(
                        x + drift * 1.5,
                        y + phase * 23. * s,
                        2. * s,
                        ACCENT.lerp(GOLD, phase).with_alpha(a * (1. - phase)),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sleep_wake_countdown_and_preview_use_their_own_triggers() {
        let mut m = Mascot::new(0);
        for _ in 0..500 {
            m.tick(AppState::Settings, 0.1, false);
        }
        assert_eq!(m.visit.unwrap().antic, Antic::Sleep);
        let t = m.visit.unwrap().time;
        m.tick(AppState::Settings, 100., true);
        assert_eq!(m.visit.unwrap().time, t);
        m.activity();
        assert_eq!(m.visit.unwrap().antic, Antic::Wake);
        m.tick_context(
            AppState::Countdown,
            0.1,
            false,
            Context {
                countdown_elapsed: Some(1.75),
                ..Context::default()
            },
        );
        assert_eq!(m.frame(1280., 720.).unwrap().sample_time, Some(1.75));
        // At zero he has arrived where he stands during the song.
        for (elapsed, arrived) in [(2.7, false), (3., true)] {
            m.tick_context(
                AppState::Countdown,
                0.1,
                false,
                Context {
                    countdown_elapsed: Some(elapsed),
                    players: 2,
                    ..Context::default()
                },
            );
            let rect = m.frame(1280., 720.).unwrap().rect;
            assert_eq!(rect == stage_spot(2, 1280., 720.), arrived);
        }
        let preview = Context {
            preview_phase: Some(0.37),
            ..Context::default()
        };
        for _ in 0..60 {
            m.tick_context(AppState::SongSelect, 0.1, false, preview);
        }
        assert_eq!(m.visit.unwrap().antic, Antic::Bob);
        assert_eq!(m.frame(1280., 720.).unwrap().sample_time, Some(0.37));
        m.tick(AppState::SongSelect, 0.1, false);
        assert!(m.visit.is_none());
    }

    #[test]
    fn results_encourage_then_bow_and_final_challenge_gets_one_lap() {
        for (score, first) in [(1200, Antic::Nod), (9500, Antic::Jump)] {
            let mut m = Mascot::new(5);
            let c = Context {
                result_score: Some(score),
                results_ready: true,
                ..Context::default()
            };
            m.tick_context(AppState::Results, 0., false, c);
            assert_eq!(m.visit.unwrap().antic, first);
            for (w, h) in [(1280., 720.), (1920., 1080.), (2560., 1440.)] {
                let frame = m.frame(w, h).unwrap();
                assert!(frame.rect.y >= h - 80. * crate::viewport_scale(w, h));
                assert!(frame.rect.bottom() <= h);
            }
            for _ in 0..25 {
                m.tick_context(AppState::Results, 0.1, false, c);
            }
            assert_eq!(m.visit.unwrap().antic, Antic::Bow);
            for _ in 0..40 {
                m.tick_context(AppState::Results, 0.1, false, c);
            }
            assert!(m.visit.is_none());
            let c = Context {
                contest_won: true,
                ..Context::default()
            };
            m.tick_context(AppState::ChallengeTable, 0., true, c);
            assert!(m.visit.is_none());
            m.tick_context(AppState::ChallengeTable, 0., false, c);
            assert_eq!(m.visit.unwrap().antic, Antic::Lap);
            for i in 0..80 {
                let frame = Visit {
                    time: i as f32 / 10.,
                    ..m.visit.unwrap()
                }
                .frame(AppState::ChallengeTable, 1280., 720.);
                assert!(frame.rect.x >= 600. && frame.rect.right() <= 1280.);
                assert!(frame.rect.y >= 0. && frame.rect.bottom() <= 104.);
            }
            for _ in 0..90 {
                m.tick_context(AppState::ChallengeTable, 0.1, false, c);
            }
            assert!(m.visit.is_none());
        }
    }

    #[test]
    fn canti_plays_a_solo_in_long_rests_and_leaves_reduced_views() {
        let mut m = Mascot::new(3);
        let mut now = |song: SongMood, dt: f32, times: usize| {
            for _ in 0..times {
                let context = Context {
                    players: 2,
                    song,
                    ..Default::default()
                };
                m.tick_context(AppState::Gameplay, dt, false, context);
            }
            m.frame(1280., 720.).map(|frame| frame.clip)
        };
        let rest = |left| SongMood {
            rest_left: Some(left),
            beat: Some(0.25),
            ..Default::default()
        };
        assert_eq!(now(SongMood::default(), 0.05, 3), Some("idle"));
        // Six seconds are too short for a solo that has to end in time.
        assert_eq!(now(rest(6.0), 0.05, 3), Some("bob"));
        assert_eq!(now(rest(12.0), 0.05, 3), Some("guitar"));
        // One solo per rest, and singing always ends it.
        assert_eq!(now(rest(8.0), 0.05, 140), Some("bob"));
        assert_eq!(now(SongMood::default(), 0.05, 1), Some("idle"));
        assert_eq!(now(rest(12.0), 0.05, 2), Some("guitar"));
        assert_eq!(now(SongMood::default(), 0.05, 1), Some("idle"));
        let hot = SongMood {
            heat: 0.9,
            ..Default::default()
        };
        assert_eq!(now(hot, 0.05, 1), Some("jump"));
        assert_eq!(now(hot, 0.05, 400), Some("idle"));
        let hidden = SongMood {
            hidden: true,
            ..hot
        };
        assert_eq!(now(hidden, 0.05, 1), None);
    }

    #[test]
    fn streaks_are_positive_bounded_and_never_replayed_after_a_dialog() {
        let mut m = Mascot::new(3);
        let c = Context {
            streak: Some((0, 9)),
            ..Context::default()
        };
        m.tick_context(AppState::Gameplay, 0.1, false, c);
        assert_eq!(m.visit.unwrap().antic, Antic::Jump);
        for _ in 0..100 {
            m.tick_context(AppState::Gameplay, 0.1, false, c);
        }
        assert!(m.visit.is_none());
        m.tick_context(AppState::ConfirmExit, 0., true, c);
        m.tick_context(AppState::Gameplay, 0.1, false, c);
        assert!(m.visit.is_none());
        for _ in 0..1000 {
            m.tick(AppState::Gameplay, 0.1, false);
        }
        assert!(m.visit.is_none(), "No jokes or sleeping during singing");
        let c = Context {
            streak: Some((0, 19)),
            ..c
        };
        m.tick_context(AppState::Gameplay, 0.1, false, c);
        assert_eq!(m.visit.unwrap().antic, Antic::Jump);
        for (w, h) in [(1280., 720.), (1920., 1080.), (2560., 1440.)] {
            assert!(
                m.frame(w, h).unwrap().rect.bottom() < StageLayout::new(1, false, w, h).sheet.top
            );
        }
    }

    #[test]
    fn visits_recur_with_quiet_gaps_and_bounded_resume() {
        let mut m = Mascot::new(12);
        let mut starts = 0;
        let mut quiet = 0.;
        let mut last = false;
        let mut kinds = Vec::new();
        for _ in 0..36000 {
            m.activity();
            m.tick(AppState::Settings, 1. / 60., false);
            if m.visit.is_some() && !last {
                if starts > 0 {
                    assert!(quiet >= 15.9);
                }
                quiet = 0.;
                starts += 1;
                kinds.push(m.visit.unwrap().antic);
            }
            if m.visit.is_none() {
                quiet += 1. / 60.;
            }
            last = m.visit.is_some();
        }
        assert!(starts > 10 && starts < 30);
        for kind in [Antic::FlyBy, Antic::WalkBy, Antic::Toast, Antic::Swoop] {
            assert!(kinds.contains(&kind));
        }
        m.visit = Some(Visit {
            antic: Antic::Toast,
            time: 1.,
            from_right: true,
        });
        m.tick(AppState::Settings, 3600., true);
        assert_eq!(m.visit.unwrap().time, 1.);
        m.tick(AppState::Settings, 3600., false);
        assert!((m.visit.unwrap().time - 1.1).abs() < 0.001);
        m.tick(AppState::Stats, 0., false);
        assert!(m.visit.is_none());
        m.tick(AppState::ModelTest, 100., false);
        assert!(m.frame(1280., 720.).is_none());
    }

    #[test]
    fn resident_canti_keeps_his_spot_on_menu_songs_and_stage() {
        let in_place = [
            Antic::Peek,
            Antic::Sneeze,
            Antic::Chase,
            Antic::Guitar,
            Antic::Sleep,
            Antic::Wake,
        ];
        for (w, h) in [(1280., 720.), (1920., 1080.), (2560., 1440.)] {
            let mut m = Mascot::new(9);
            m.tick(AppState::MainMenu, 0., false);
            let home = m.frame(w, h).unwrap().rect;
            for i in 0..36000 {
                if i % 1800 != 1799 {
                    m.activity();
                }
                m.tick(AppState::MainMenu, 1. / 60., false);
                let frame = m.frame(w, h).expect("Canti is always on the main menu");
                assert_eq!(frame.rect.x, home.x, "no entrance from the edge");
                assert_eq!(frame.yaw, facing(0., PERFORMING), "keeps facing the menu");
                if let Some(v) = m.visit {
                    assert!(in_place.contains(&v.antic), "{:?}", v.antic);
                } else {
                    assert_eq!(frame.clip, "idle");
                }
            }
            // A playing preview makes him bob in sync on the song carousel.
            let preview = Context {
                preview_phase: Some(0.25),
                ..Context::default()
            };
            m.tick_context(AppState::SongSelect, 0.1, false, preview);
            let frame = m.frame(w, h).unwrap();
            assert_eq!((frame.clip, frame.sample_time), ("bob", Some(0.25)));
            // Reduced motion: present, but one still idle pose.
            let reduced = Context {
                motion_mode: rsing_library::MotionMode::Reduced,
                ..Context::default()
            };
            m.tick_context(AppState::MainMenu, 0.1, false, reduced);
            let frame = m.frame(w, h).unwrap();
            assert_eq!((frame.clip, frame.sample_time), ("idle", Some(0.)));
            // The song carousel keeps him beside the title, facing it.
            m.tick(AppState::SongSelect, 0.1, false);
            let frame = m.frame(w, h).unwrap();
            assert!(frame.rect.right() < w * 0.35 && frame.rect.bottom() < h * 0.92);
            assert_eq!(frame.yaw, facing(1., PERFORMING));
            // Singing with three or more players keeps the lyrics clear: no
            // permanent place. With one or two he stands beside their cards.
            let singers = |players| Context {
                players,
                ..Context::default()
            };
            m.tick_context(AppState::Gameplay, 0.1, false, singers(4));
            assert!(m.frame(w, h).is_none());
            for players in [1, 2] {
                m.tick_context(AppState::Gameplay, 0.1, false, singers(players));
                let frame = m.frame(w, h).expect("on stage beside the singers");
                let sheet = StageLayout::new(1, false, w, h).sheet;
                assert!(frame.rect.bottom() < sheet.top && frame.rect.y > 70. * sheet.scale);
                // Never over the right-aligned score cards. The rectangle of
                // the figure has free space at both sides.
                let cards = StageLayout::new(players, false, w, h).cards_left();
                let body = frame.rect.w * 0.2;
                assert!(frame.rect.x >= 0. && frame.rect.right() - body <= cards);
                assert_eq!(frame.clip, "idle");
            }
            // Other screens still only get visits.
            m.tick(AppState::Stats, 0.1, false);
            assert!(m.frame(w, h).is_none());
        }
    }

    #[test]
    fn he_stays_away_from_the_places_that_were_taken_from_him() {
        use rsing_library::{CantiPlace, MotionMode};
        let at = |place| Context {
            place,
            players: 1,
            ..Context::default()
        };
        let singing = [
            AppState::Countdown,
            AppState::Gameplay,
            AppState::ConfirmExit,
        ];
        let mut m = Mascot::new(3);
        for screen in singing.into_iter().chain([AppState::MainMenu]) {
            m.tick_context(screen, 0.1, false, at(CantiPlace::NotSinging));
            let shown = m.frame(1280., 720.).is_some();
            assert_eq!(shown, screen == AppState::MainMenu, "{screen:?}");
            m.tick_context(screen, 0.1, false, at(CantiPlace::Nowhere));
            assert!(m.frame(1280., 720.).is_none(), "{screen:?}");
        }
        // Before he goes, he asks. He stands on the dialog and fits the screen.
        for motion_mode in [MotionMode::Normal, MotionMode::Reduced] {
            let context = Context {
                motion_mode,
                ..Context::default()
            };
            for (w, h) in [(1280., 720.), (1024., 768.), (2560., 1080.)] {
                let mut m = Mascot::new(3);
                for _ in 0..700 {
                    m.tick_context(AppState::ConfirmCanti, 0.1, false, context);
                }
                let frame = m.frame(w, h).unwrap();
                assert_eq!(frame.clip, "sad");
                let s = crate::viewport_scale(w, h);
                let feet = frame.rect.y + frame.rect.h * MASCOT_FLOOR;
                assert!((feet - (h / 2. - 86. * s)).abs() < 0.1 && frame.rect.y >= 0.);
                assert_eq!(
                    frame.sample_time.is_some(),
                    motion_mode == MotionMode::Reduced
                );
            }
        }
        // Woken up a moment ago, he asks all the same.
        let mut m = Mascot::new(3);
        m.tick(AppState::Settings, 0.1, false);
        m.start(Antic::Wake);
        m.tick(AppState::ConfirmCanti, 0.1, false);
        assert_eq!(m.visit.unwrap().antic, Antic::Sad);
        // He may stay after all.
        let mut m = Mascot::new(3);
        m.tick(AppState::ConfirmCanti, 0.1, false);
        m.rejoice();
        m.tick(AppState::Settings, 0.1, false);
        assert_eq!(m.frame(1280., 720.).unwrap().clip, "jump");
    }

    #[test]
    fn no_sentence_names_him_while_he_is_gone() {
        for language in rsing_library::Language::ALL {
            crate::i18n::set_language(language);
            for here in [true, false] {
                set_gone(!here);
                assert_eq!(tagline().contains("Canti"), here, "{language:?}");
                assert_eq!(greeting().contains("Canti"), here, "{language:?}");
            }
        }
        set_gone(false);
        crate::i18n::set_language(rsing_library::Language::default());
    }

    #[test]
    fn setup_visits_never_stand_on_a_control() {
        use crate::navigation::SetupLayout;
        let overlaps = |a: Rect, b: Rect| {
            a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
        };
        for (w, h) in [
            (1280., 720.),
            (1920., 1080.),
            (2560., 1440.),
            (2560., 1080.),
        ] {
            let s = crate::viewport_scale(w, h);
            let left = (w - 1280. * s) / 2.;
            let on_page = |r: &Rect| Rect::new(left + r.x * s, r.y * s, r.w * s, r.h * s);
            for (screen, challenge, players) in [
                (AppState::PlayerSelect, false, 1..=MAX_PLAYERS),
                (AppState::ChallengeSetup, true, 2..=9),
                (AppState::SingMenu, false, 0..=0),
                (AppState::PartyMenu, false, 0..=0),
                (AppState::PitchTest, false, 0..=0),
            ] {
                let controls: Vec<_> = if screen.is_menu() {
                    use crate::menu::Entry;
                    let page = crate::mode_cards::CardPage::complete(Entry::Party);
                    // The question at the head, and the cards below it.
                    let question = Rect::new(80., 28., 860., 90.);
                    let mut controls = vec![on_page(&question)];
                    controls.extend(page.places().iter().map(on_page));
                    controls
                } else if screen == AppState::PitchTest {
                    // Chips, then the cards and settings below them.
                    vec![
                        Rect::new(w * 0.29, h * 0.10, w * 0.42, h * 0.08),
                        Rect::new(0., h * 0.202, w, h * 0.8),
                    ]
                } else {
                    let layouts = players.map(|n| SetupLayout::new(n, challenge));
                    layouts
                        .flat_map(|layout| layout.targets.iter().map(on_page).collect::<Vec<_>>())
                        .collect()
                };
                let mut m = Mascot::new(11);
                let mut kinds = std::collections::HashSet::new();
                for i in 0..18000 {
                    m.activity();
                    // A new profile makes him nod as well.
                    let context = Context {
                        profile_confirmation: Some(i / 3000),
                        ..Context::default()
                    };
                    m.tick_context(screen, 1. / 30., false, context);
                    let Some(f) = m.frame(w, h) else { continue };
                    kinds.insert(f.clip);
                    let size = f.rect.h;
                    let floor = f.rect.y + size * MASCOT_FLOOR;
                    // The figure without the free space around it.
                    let body = Rect::new(
                        f.rect.centerx() - size * 0.5,
                        floor - size * 0.75,
                        size,
                        size * 0.75,
                    );
                    for control in &controls {
                        assert!(!overlaps(body, *control), "{screen:?} {}: {body:?}", f.clip);
                    }
                }
                // Nobody makes a profile between the cards, so he never nods there.
                let least = if screen.is_menu() { 5 } else { 6 };
                assert!(kinds.len() >= least, "{screen:?}: {kinds:?}");
            }
        }
    }

    #[test]
    fn singing_stays_above_notes_and_scorch_follows_fire() {
        for (w, h) in [(1280., 720.), (1920., 1080.), (2560., 1440.)] {
            for antic in [Antic::FlyBy, Antic::WalkBy, Antic::Toast, Antic::Swoop] {
                for i in 0..600 {
                    let visit = Visit {
                        antic,
                        time: i as f32 / 60.,
                        from_right: true,
                    };
                    let f = visit.frame(AppState::Gameplay, w, h);
                    assert!(f.rect.bottom() < StageLayout::new(1, false, w, h).sheet.top);
                    assert!(f.scorch == 0. || visit.time > 3.65);
                    assert!(f.rect.x.is_finite());
                }
            }
        }
    }
}
