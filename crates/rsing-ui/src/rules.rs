//! Rules of a round in a Challenge or in Teams: what the singers see, how points
//! change, when a song ends, who is out and who wins.
//!
//! Everything here is pure. The scoring engine never knows about a mode: a
//! [`Referee`] reads its scores and keeps the points that count in this round.
//! All chance comes from a seed.

use crate::rng::Lcg;
use crate::show::Hidden;

/// The most points that a singer can have.
const MAX_POINTS: f64 = 10_000.0;
/// Nobody can see more people at once on the singing screen.
pub const MAX_SINGERS: usize = 6;
/// The lead that wins in Win by 500.
const WIN_BY: i64 = 500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Duel,
    Blind,
    Unscored,
    BlindUnscored,
    BlindInLead,
    FirstTo5000,
    BlindTo5000,
    UnscoredTo5000,
    Secret5000,
    AtLeast3500,
    AtLeast5000,
    AtLeast7500,
    Reach7000,
    AtMost3000,
    Lead500,
    Lead1000,
    Lead2000,
    Lead3000,
    WinBy500,
    Behind1000,
    PitchPerfect,
    BattleLines,
    LineBonus,
    LinePoints,
    Handicap5000,
    Handicap1000,
    Regulator,
    Joker,
    ThousandMarks,
    ScoreSwap,
    TeamSinging,
    MusicOff,
    Medley,
    MedleyBlind,
    MedleyBlindInLead,
    MedleyUnscored,
    MedleyMusicOff,
    MedleySurprise,
    MedleyBlindSurprise,
}

/// The modes as the list shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModeGroup {
    Duel,
    Goal,
    Lead,
    Bar,
    Balance,
    Special,
    Medley,
}

impl ModeGroup {
    pub const ALL: [Self; 7] = [
        Self::Duel,
        Self::Goal,
        Self::Lead,
        Self::Bar,
        Self::Balance,
        Self::Special,
        Self::Medley,
    ];

    /// English name, for `tr`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Duel => "Duel",
            Self::Goal => "Goal",
            Self::Lead => "Lead",
            Self::Bar => "Bar",
            Self::Balance => "Balance",
            Self::Special => "Special",
            Self::Medley => "Medley",
        }
    }
}

/// What the singers of a round see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sight {
    pub notes: bool,
    pub scores: bool,
    pub lyrics: bool,
    pub bar: bool,
}

impl Sight {
    /// The parts that go from the singing screen. The bar is drawn by the rules.
    pub fn hidden(self) -> Hidden {
        Hidden {
            notes: !self.notes,
            scores: !self.scores,
            lyrics: !self.lyrics,
            time: false,
        }
    }
}

/// The songs of a medley round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MedleyPlan {
    pub songs: usize,
    /// So many are drawn and shown before the round; the others are a surprise.
    pub chosen: usize,
}

/// What a contest offers a mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conditions {
    /// Singers or teams at the microphones.
    pub singers: usize,
    /// Members of the largest team; 1 if everybody sings alone.
    pub team_size: usize,
    pub jokers: usize,
    /// Songs of the chosen source that have a medley section.
    pub medley_songs: usize,
    /// There are standings in which somebody can be last.
    pub table: bool,
}

/// Why a contest cannot offer a mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    /// Not a number of singers for a round.
    Singers,
    /// No team has two members who could pass the microphone on.
    Team,
    /// Fewer jokers than the bonus asks for, see [`JOKERS_FOR_BONUS`].
    Jokers,
    /// Nobody is last without standings.
    Table,
    /// So many songs with a section for a medley are needed, and so many are there.
    Songs { needed: usize, found: usize },
}

impl Mode {
    pub const ALL: [Self; 39] = [
        Self::Duel,
        Self::Blind,
        Self::Unscored,
        Self::BlindUnscored,
        Self::BlindInLead,
        Self::FirstTo5000,
        Self::BlindTo5000,
        Self::UnscoredTo5000,
        Self::Secret5000,
        Self::AtLeast3500,
        Self::AtLeast5000,
        Self::AtLeast7500,
        Self::Reach7000,
        Self::AtMost3000,
        Self::Lead500,
        Self::Lead1000,
        Self::Lead2000,
        Self::Lead3000,
        Self::WinBy500,
        Self::Behind1000,
        Self::PitchPerfect,
        Self::BattleLines,
        Self::LineBonus,
        Self::LinePoints,
        Self::Handicap5000,
        Self::Handicap1000,
        Self::Regulator,
        Self::Joker,
        Self::ThousandMarks,
        Self::ScoreSwap,
        Self::TeamSinging,
        Self::MusicOff,
        Self::Medley,
        Self::MedleyBlind,
        Self::MedleyBlindInLead,
        Self::MedleyUnscored,
        Self::MedleyMusicOff,
        Self::MedleySurprise,
        Self::MedleyBlindSurprise,
    ];

    /// Name in the settings file and the statistics. It never changes.
    pub fn code(self) -> &'static str {
        match self {
            Self::Duel => "duel",
            Self::Blind => "blind",
            Self::Unscored => "unscored",
            Self::BlindUnscored => "blind_unscored",
            Self::BlindInLead => "blind_in_lead",
            Self::FirstTo5000 => "first_to_5000",
            Self::BlindTo5000 => "blind_to_5000",
            Self::UnscoredTo5000 => "unscored_to_5000",
            Self::Secret5000 => "secret_5000",
            Self::AtLeast3500 => "at_least_3500",
            Self::AtLeast5000 => "at_least_5000",
            Self::AtLeast7500 => "at_least_7500",
            Self::Reach7000 => "reach_7000",
            Self::AtMost3000 => "at_most_3000",
            Self::Lead500 => "lead_500",
            Self::Lead1000 => "lead_1000",
            Self::Lead2000 => "lead_2000",
            Self::Lead3000 => "lead_3000",
            Self::WinBy500 => "win_by_500",
            Self::Behind1000 => "behind_1000",
            Self::PitchPerfect => "pitch_perfect",
            Self::BattleLines => "battle_lines",
            Self::LineBonus => "line_bonus",
            Self::LinePoints => "line_points",
            Self::Handicap5000 => "handicap_5000",
            Self::Handicap1000 => "handicap_1000",
            Self::Regulator => "regulator",
            Self::Joker => "joker",
            Self::ThousandMarks => "thousand_marks",
            Self::ScoreSwap => "score_swap",
            Self::TeamSinging => "team_singing",
            Self::MusicOff => "music_off",
            Self::Medley => "medley",
            Self::MedleyBlind => "medley_blind",
            Self::MedleyBlindInLead => "medley_blind_in_lead",
            Self::MedleyUnscored => "medley_unscored",
            Self::MedleyMusicOff => "medley_music_off",
            Self::MedleySurprise => "medley_surprise",
            Self::MedleyBlindSurprise => "medley_blind_surprise",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.code() == code)
    }

    /// English name, for `tr`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Duel => "Duel",
            Self::Blind => "Blind",
            Self::Unscored => "Unscored Battle",
            Self::BlindUnscored => "Blind and unscored",
            Self::BlindInLead => "Blind in Lead",
            Self::FirstTo5000 => "First to 5000",
            Self::BlindTo5000 => "Blind to 5000",
            Self::UnscoredTo5000 => "Unscored to 5000",
            Self::Secret5000 => "Secret 5000",
            Self::AtLeast3500 => "At least 3500",
            Self::AtLeast5000 => "At least 5000",
            Self::AtLeast7500 => "At least 7500",
            Self::Reach7000 => "Reach 7000",
            Self::AtMost3000 => "At most 3000",
            Self::Lead500 => "Lead by 500",
            Self::Lead1000 => "Lead by 1000",
            Self::Lead2000 => "Lead by 2000",
            Self::Lead3000 => "Lead by 3000",
            Self::WinBy500 => "Win by 500",
            Self::Behind1000 => "1000 behind",
            Self::PitchPerfect => "Pitch Perfect",
            Self::BattleLines => "Battle Lines",
            Self::LineBonus => "Line Bonus",
            Self::LinePoints => "Line Points",
            Self::Handicap5000 => "Handicap 5000",
            Self::Handicap1000 => "Handicap 1000",
            Self::Regulator => "Regulator",
            Self::Joker => "Joker Bonus",
            Self::ThousandMarks => "Thousand Marks",
            Self::ScoreSwap => "Score Swap",
            Self::TeamSinging => "Team Singing",
            Self::MusicOff => "Music Off",
            Self::Medley => "Medley",
            Self::MedleyBlind => "Blind Medley",
            Self::MedleyBlindInLead => "Blind in Lead Medley",
            Self::MedleyUnscored => "Unscored Medley",
            Self::MedleyMusicOff => "Music Off Medley",
            Self::MedleySurprise => "Surprise Medley",
            Self::MedleyBlindSurprise => "Blind Surprise Medley",
        }
    }

    /// The rule in one or two English sentences, for `tr`.
    pub fn rule(self) -> &'static str {
        match self {
            Self::Duel => "The highest score wins.",
            Self::Blind => "You see no notes. The highest score wins.",
            Self::Unscored => "You see no scores until the end. The highest score wins.",
            Self::BlindUnscored => "You see neither notes nor scores. The highest score wins.",
            Self::BlindInLead => "Ink covers the notes of whoever leads. The highest score wins.",
            Self::FirstTo5000 => "Whoever has 5000 points first wins, and the song ends.",
            Self::BlindTo5000 => "You see no notes. Whoever has 5000 points first wins, and the song ends.",
            Self::UnscoredTo5000 => "You see no scores. Whoever has 5000 points first wins, and the song ends.",
            Self::Secret5000 => "You see no scores and sing the whole song. Everybody with 5000 points or more wins.",
            Self::AtLeast3500 => "The highest score wins, but only from 3500 points on.",
            Self::AtLeast5000 => "The highest score wins, but only from 5000 points on.",
            Self::AtLeast7500 => "The highest score wins, but only from 7500 points on.",
            Self::Reach7000 => "Everybody with 7000 points or more wins.",
            Self::AtMost3000 => "You see no notes. The highest score wins, but with more than 3000 points you lose.",
            Self::Lead500 => "The song ends when somebody leads by 500 points. Otherwise the highest score wins.",
            Self::Lead1000 => "The song ends when somebody leads by 1000 points. Otherwise the highest score wins.",
            Self::Lead2000 => "The song ends when somebody leads by 2000 points. Otherwise the highest score wins.",
            Self::Lead3000 => "The song ends when somebody leads by 3000 points. Otherwise the highest score wins.",
            Self::WinBy500 => "You win only if you lead by 500 points at the end of the song.",
            Self::Behind1000 => "Whoever is more than 1000 points behind is out.",
            Self::PitchPerfect => "Good lines fill your bar. A full bar is one hit, and the bar starts again. The most hits win.",
            Self::BattleLines => "Keep your bar above the mark, or you are out. The mark rises twice during the song.",
            Self::LineBonus => "Good lines fill your bar. The song ends at a secret score, and the fuller bar wins.",
            Self::LinePoints => "New points count only as much as your bar is full. The highest score wins.",
            Self::Handicap5000 => "Whoever has 5000 points first gets 10% less from then on. The highest score wins.",
            Self::Handicap1000 => "Whoever leads by 1000 points gets 10% less from then on. The highest score wins.",
            Self::Regulator => "The singer lowest in the standings gets 10% more points. The highest score wins.",
            Self::Joker => "With 4 or more jokers left you get 5% more points. The highest score wins.",
            Self::ThousandMarks => "Whoever reaches a new thousand first gets a mark. The most marks win.",
            Self::ScoreSwap => "The scores change places now and then, and nobody knows when. The highest score wins.",
            Self::TeamSinging => "Pass the microphone to the next one of your team when the game says so. The highest score wins.",
            Self::MusicOff => "The music stops for a line now and then. The highest score wins.",
            Self::Medley => "Parts of 5 songs in a row. The highest score wins.",
            Self::MedleyBlind => "Parts of 5 songs in a row, and you see no notes. The highest score wins.",
            Self::MedleyBlindInLead => "Parts of 5 songs in a row, and ink covers the notes of whoever leads. The highest score wins.",
            Self::MedleyUnscored => "Parts of 5 songs in a row, and you see no scores. The highest score wins.",
            Self::MedleyMusicOff => "Parts of 5 songs in a row, and the music stops for a line now and then. The highest score wins.",
            Self::MedleySurprise => "Parts of 5 songs in a row. You know only the first one. The highest score wins.",
            Self::MedleyBlindSurprise => "Parts of 5 songs in a row. You know only the first one and see no notes. The highest score wins.",
        }
    }

    pub fn group(self) -> ModeGroup {
        match self {
            Self::Duel | Self::Blind | Self::Unscored | Self::BlindUnscored | Self::BlindInLead => {
                ModeGroup::Duel
            }
            Self::FirstTo5000
            | Self::BlindTo5000
            | Self::UnscoredTo5000
            | Self::Secret5000
            | Self::AtLeast3500
            | Self::AtLeast5000
            | Self::AtLeast7500
            | Self::Reach7000
            | Self::AtMost3000 => ModeGroup::Goal,
            Self::Lead500
            | Self::Lead1000
            | Self::Lead2000
            | Self::Lead3000
            | Self::WinBy500
            | Self::Behind1000 => ModeGroup::Lead,
            Self::PitchPerfect | Self::BattleLines | Self::LineBonus | Self::LinePoints => {
                ModeGroup::Bar
            }
            Self::Handicap5000 | Self::Handicap1000 | Self::Regulator | Self::Joker => {
                ModeGroup::Balance
            }
            Self::ThousandMarks | Self::ScoreSwap | Self::TeamSinging | Self::MusicOff => {
                ModeGroup::Special
            }
            Self::Medley
            | Self::MedleyBlind
            | Self::MedleyBlindInLead
            | Self::MedleyUnscored
            | Self::MedleyMusicOff
            | Self::MedleySurprise
            | Self::MedleyBlindSurprise => ModeGroup::Medley,
        }
    }

    /// One of the 19 modes of the standard selection.
    pub fn standard(self) -> bool {
        matches!(
            self,
            Self::Duel
                | Self::Blind
                | Self::Unscored
                | Self::BlindInLead
                | Self::FirstTo5000
                | Self::BlindTo5000
                | Self::UnscoredTo5000
                | Self::Lead500
                | Self::Lead1000
                | Self::PitchPerfect
                | Self::BattleLines
                | Self::MusicOff
        ) || self.medley().is_some()
    }

    pub fn standard_selection() -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|mode| mode.standard())
            .collect()
    }

    pub fn sight(self) -> Sight {
        let blind = matches!(
            self,
            Self::Blind
                | Self::BlindUnscored
                | Self::BlindTo5000
                | Self::AtMost3000
                | Self::MedleyBlind
                | Self::MedleyBlindSurprise
        );
        let unscored = matches!(
            self,
            Self::Unscored
                | Self::BlindUnscored
                | Self::UnscoredTo5000
                | Self::Secret5000
                | Self::MedleyUnscored
        );
        Sight {
            notes: !blind,
            scores: !unscored,
            lyrics: true,
            bar: self.group() == ModeGroup::Bar,
        }
    }

    pub fn medley(self) -> Option<MedleyPlan> {
        const SONGS: usize = 5;
        let chosen = match self {
            Self::Medley
            | Self::MedleyBlind
            | Self::MedleyBlindInLead
            | Self::MedleyUnscored
            | Self::MedleyMusicOff => SONGS,
            Self::MedleySurprise | Self::MedleyBlindSurprise => 1,
            _ => return None,
        };
        Some(MedleyPlan {
            songs: SONGS,
            chosen,
        })
    }

    /// Ink runs over the notes of whoever leads. Everybody needs an own note
    /// sheet then, or it would cover those of the others, too.
    pub fn inks_leader(self) -> bool {
        matches!(self, Self::BlindInLead | Self::MedleyBlindInLead)
    }

    /// The song is silent for some lines, see [`crate::silence`].
    pub fn stops_music(self) -> bool {
        matches!(self, Self::MusicOff | Self::MedleyMusicOff)
    }

    /// Whether the points that count can differ from what was sung.
    pub fn changes_scores(self) -> bool {
        matches!(
            self,
            Self::LinePoints
                | Self::Handicap5000
                | Self::Handicap1000
                | Self::Regulator
                | Self::Joker
                | Self::ScoreSwap
        )
    }

    /// Whether points decide between two singers who both fulfill the rule. In the other
    /// modes it is hits, marks, the bar, who was first, or nothing but the rule.
    pub fn decided_by_points(self) -> bool {
        self.goal().is_none()
            && !matches!(
                self,
                Self::Secret5000
                    | Self::Reach7000
                    | Self::PitchPerfect
                    | Self::ThousandMarks
                    | Self::LineBonus
                    | Self::BattleLines
            )
    }

    /// The countdown and the final verdict use the same list. A mode that
    /// can end early stays unranked even if everyone sings the whole song.
    pub fn promises_records(self) -> bool {
        matches!(
            self,
            Self::Duel
                | Self::Blind
                | Self::Unscored
                | Self::BlindUnscored
                | Self::BlindInLead
                | Self::Secret5000
                | Self::AtLeast3500
                | Self::AtLeast5000
                | Self::AtLeast7500
                | Self::Reach7000
                | Self::WinBy500
                | Self::ThousandMarks
        )
    }

    /// Whether a contest can offer the mode.
    pub fn playable(self, with: Conditions) -> bool {
        self.obstacle(with).is_none()
    }

    /// Why a contest cannot offer the mode.
    pub fn obstacle(self, with: Conditions) -> Option<Obstacle> {
        if !(2..=MAX_SINGERS).contains(&with.singers) {
            return Some(Obstacle::Singers);
        }
        let missing = match self {
            Self::TeamSinging => (with.team_size < 2).then_some(Obstacle::Team),
            Self::Joker => (with.jokers < JOKERS_FOR_BONUS).then_some(Obstacle::Jokers),
            Self::Regulator => (!with.table).then_some(Obstacle::Table),
            _ => None,
        };
        let songs = || {
            let needed = self.songs_needed(with.medley_songs)?;
            let found = with.medley_songs;
            Some(Obstacle::Songs { needed, found })
        };
        missing.or_else(songs)
    }

    /// How many songs a medley needs, if the source has fewer: only so many of
    /// its songs have a medley section.
    pub fn songs_needed(self, medley_songs: usize) -> Option<usize> {
        let needed = self.medley()?.songs;
        (medley_songs < needed).then_some(needed)
    }

    fn goal(self) -> Option<f64> {
        match self {
            Self::FirstTo5000 | Self::BlindTo5000 | Self::UnscoredTo5000 => Some(5_000.0),
            _ => None,
        }
    }

    /// From this score on a singer can win at all.
    fn floor(self) -> Option<f64> {
        match self {
            Self::AtLeast3500 => Some(3_500.0),
            Self::AtLeast5000 | Self::Secret5000 => Some(5_000.0),
            Self::AtLeast7500 => Some(7_500.0),
            Self::Reach7000 => Some(7_000.0),
            _ => None,
        }
    }

    fn lead(self) -> Option<f64> {
        match self {
            Self::Lead500 => Some(500.0),
            Self::Lead1000 => Some(1_000.0),
            Self::Lead2000 => Some(2_000.0),
            Self::Lead3000 => Some(3_000.0),
            _ => None,
        }
    }
}

/// How the modes of a contest follow each other.
///
/// Every mode comes once before one comes a second time. `duels` is the share of
/// normal duels in percent: 0 treats the duel like every other mode, and with
/// more, so many of the `count` rounds are duels, anywhere between the others.
pub fn draw_modes(selected: &[Mode], duels: i64, count: usize, seed: u64) -> Vec<Mode> {
    deal_modes(selected, duels, count, seed).0
}

/// The same with the modes that rounds added later get before one comes a second time.
pub(crate) fn deal_modes(
    selected: &[Mode],
    duels: i64,
    count: usize,
    seed: u64,
) -> (Vec<Mode>, Vec<Mode>) {
    let mut rng = seeded(seed);
    let share = duels.clamp(0, 100) as usize;
    let set = mixed_modes(selected, duels);
    if set.is_empty() {
        return (vec![Mode::Duel; count], Vec::new());
    }
    let mut duels = (count * share + 50) / 100;
    let mut modes: Vec<Mode> = Vec::with_capacity(count);
    let mut bag = Vec::new();
    while modes.len() < count {
        let rounds = count - modes.len();
        let others = rounds - duels;
        let duel = if set.len() == 1 && duels > 0 && others > 0 {
            // Only duels can keep a single mode from coming twice in a row.
            modes.last() == Some(&set[0]) || (duels >= others && rng.below(rounds) < duels)
        } else {
            duels > 0 && rng.below(rounds) < duels
        };
        let mode = if duel {
            duels -= 1;
            Mode::Duel
        } else {
            take_mode(&set, &mut bag, modes.last().copied(), &mut rng)
        };
        modes.push(mode);
    }
    (modes, bag)
}

/// A mode for one more round behind `last`. `bag` holds what comes before a mode comes a
/// second time.
pub(crate) fn another_mode(
    selected: &[Mode],
    duels: i64,
    bag: &mut Vec<Mode>,
    last: Option<Mode>,
    rng: &mut Lcg,
) -> Mode {
    let set = mixed_modes(selected, duels);
    if set.is_empty() || (rng.below(100) as i64) < duels {
        return Mode::Duel;
    }
    bag.retain(|mode| set.contains(mode));
    take_mode(&set, bag, last, rng)
}

/// The selected modes once each, without the duel if that has its own share.
fn mixed_modes(selected: &[Mode], duels: i64) -> Vec<Mode> {
    let mut set: Vec<Mode> = Vec::new();
    for &mode in selected {
        if !set.contains(&mode) && (duels <= 0 || mode != Mode::Duel) {
            set.push(mode);
        }
    }
    set
}

/// Any mode of the bag, which is filled with the whole set when it is empty.
fn take_mode(set: &[Mode], bag: &mut Vec<Mode>, last: Option<Mode>, rng: &mut Lcg) -> Mode {
    if bag.is_empty() {
        bag.extend(set);
    }
    let mut pick = rng.below(bag.len());
    // The last one of a set does not open the next one.
    if last == Some(bag[pick]) {
        pick = bag.iter().position(|m| m != &bag[pick]).unwrap_or(pick);
    }
    bag.swap_remove(pick)
}

/// A random stream that differs for neighboring seeds from the first number on.
pub(crate) fn seeded(seed: u64) -> Lcg {
    let mut rng = Lcg(seed ^ 0x9E37_79B9_7F4A_7C15);
    rng.next_u64();
    rng
}

/// Both singers need so many results before the handicap knows them.
pub const HANDICAP_RESULTS: usize = 4;
/// So many of the latest results make the average.
pub const HANDICAP_WINDOW: usize = 10;

/// What the points of every singer are multiplied with, from the average of
/// their latest results. The weakest one keeps everything. If one of them is not
/// known, nobody loses anything.
pub fn handicap(averages: &[Option<f64>]) -> Vec<f64> {
    let known: Option<Vec<f64>> = averages.iter().copied().collect();
    let Some(known) = known.filter(|known| !known.is_empty()) else {
        return vec![1.0; averages.len()];
    };
    let weakest = known.iter().copied().fold(f64::INFINITY, f64::min);
    let factor = |average: f64| 1.0 - (average - weakest) / MAX_POINTS / 1.75;
    known.into_iter().map(factor).collect()
}

/// The rating bar of a singer: 0 to 99, moved by every finished line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar(i32);

impl Bar {
    pub const START: i32 = 50;
    pub const FULL: i32 = 99;

    /// `share` of the line that was hit, 0 to 1.
    pub fn line(&mut self, share: f64) {
        self.0 = crate::stage_extras::next_rating(self.0, share.clamp(0.0, 1.0));
    }

    pub fn value(self) -> i32 {
        self.0
    }
}

impl Default for Bar {
    fn default() -> Self {
        Self(Self::START)
    }
}

/// From so many jokers on, `Joker Bonus` gives something.
pub const JOKERS_FOR_BONUS: usize = 4;
/// So many lines before the microphone goes on, the next singer is announced.
const TURN_NOTICE: usize = 2;

/// Team Singing: the microphone goes on after so many lines. In a big team it is earlier, so
/// that everybody has a turn.
fn lines_per_turn(lines: usize, members: usize) -> usize {
    const FEWEST: usize = 2;
    const MOST: usize = 7;
    (lines / members.max(1)).clamp(FEWEST, MOST)
}

/// What is known of a singer or team before the round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrant {
    pub jokers: usize,
    /// Alone behind all others of the round in the standings.
    pub last: bool,
    pub handicap: f64,
    /// Members of the team who pass the microphone on.
    pub members: usize,
}

impl Default for Entrant {
    fn default() -> Self {
        Self {
            jokers: 0,
            last: false,
            handicap: 1.0,
            members: 1,
        }
    }
}

/// One singer or team in the round.
#[derive(Clone, Copy, Debug)]
pub struct Contestant {
    entrant: Entrant,
    raw: i64,
    points: f64,
    /// New points are multiplied with it, because of a mode.
    factor: f64,
    pub bar: Bar,
    /// Hits of Pitch Perfect or marks of the thousands.
    pub marks: u32,
    lines: usize,
    pub out: bool,
    /// Lines that were over when this singer had to leave.
    out_after: usize,
    won: bool,
}

/// Something that the singing screen shows for a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// A full bar in Pitch Perfect.
    Hit(usize),
    Mark(usize),
    Out(usize),
    Slower(usize),
    Swapped,
    /// The mark of Battle Lines has risen.
    Raised,
}

impl Moment {
    pub const SHOWN_MS: f64 = 2_000.0;
}

/// Watches a round and keeps the points that count.
#[derive(Clone, Debug)]
pub struct Referee {
    mode: Mode,
    contestants: Vec<Contestant>,
    /// Lines of the song that somebody can score in.
    total_lines: usize,
    /// Line Bonus: the song ends when somebody has so many points.
    secret: f64,
    next_swap_ms: Option<f64>,
    next_mark: f64,
    limit: i32,
    rng: Lcg,
    moments: Vec<(Moment, f64)>,
    now_ms: Option<f64>,
    ended: bool,
    /// Points from the songs of a medley before this one.
    before: Vec<i64>,
    /// Who was ahead when everybody had finished the same line.
    leader: Option<usize>,
}

/// What happened in a song since the last look.
#[derive(Clone, Copy, Debug, Default)]
pub struct Progress<'a> {
    /// Position in the song.
    pub now_ms: f64,
    /// Scores of the engine, one per singer.
    pub scores: &'a [i64],
    /// Finished lines: singer and share that was hit.
    pub lines: &'a [(usize, f64)],
}

impl Referee {
    pub fn new(mode: Mode, entrants: &[Entrant], total_lines: usize, seed: u64) -> Self {
        let mut rng = seeded(seed);
        let contestants = entrants
            .iter()
            .map(|&entrant| Contestant {
                entrant,
                raw: 0,
                points: 0.0,
                factor: match mode {
                    Mode::Regulator if entrant.last => 1.1,
                    Mode::Joker if entrant.jokers >= JOKERS_FOR_BONUS => 1.05,
                    _ => 1.0,
                },
                bar: Bar::default(),
                marks: 0,
                lines: 0,
                out: false,
                out_after: 0,
                won: false,
            })
            .collect();
        Self {
            mode,
            contestants,
            total_lines,
            secret: rng.uniform(4_000.0, 8_000.0).round(),
            next_swap_ms: None,
            next_mark: 1_000.0,
            limit: 20,
            rng,
            moments: Vec::new(),
            now_ms: None,
            ended: false,
            before: vec![0; entrants.len()],
            leader: None,
        }
    }

    /// A medley goes on: whoever was ahead in its songs before still is.
    pub fn after(mut self, before: impl IntoIterator<Item = i64>) -> Self {
        for (own, points) in self.before.iter_mut().zip(before) {
            *own = points;
        }
        self.leader = self.ahead();
        self
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn contestants(&self) -> &[Contestant] {
        &self.contestants
    }

    /// The song is decided before its end.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// The points that count, one per singer.
    pub fn points(&self) -> Vec<i64> {
        self.contestants.iter().map(Contestant::points).collect()
    }

    /// Whether the points can differ from those of the scoring engine.
    pub fn changes_scores(&self) -> bool {
        let handicap = |c: &Contestant| c.entrant.handicap != 1.0;
        self.mode.changes_scores() || self.contestants.iter().any(handicap)
    }

    /// Whose notes are under the ink: whoever leads alone.
    pub fn inked(&self) -> Option<usize> {
        self.leader.filter(|_| self.mode.inks_leader())
    }

    /// The value that the bar has to stay above, for Battle Lines.
    pub fn limit(&self) -> Option<i32> {
        (self.mode == Mode::BattleLines).then_some(self.limit)
    }

    /// What has just happened, the newest last.
    pub fn moments(&self) -> impl Iterator<Item = Moment> + '_ {
        self.moments.iter().map(|(moment, _)| *moment)
    }

    /// Team Singing: which member of a team sings, who is next, and in how many
    /// lines the microphone goes on, as soon as that is near.
    pub fn turn(&self, team: usize) -> Option<(usize, Option<(usize, usize)>)> {
        if self.mode != Mode::TeamSinging {
            return None;
        }
        let contestant = self.contestants.get(team)?;
        let members = contestant.entrant.members.max(1);
        let length = lines_per_turn(self.total_lines, members);
        let turn = contestant.lines / length;
        let left = length - contestant.lines % length;
        let more = self.total_lines > contestant.lines + left;
        let next =
            (left <= TURN_NOTICE && more && members > 1).then_some(((turn + 1) % members, left));
        Some((turn % members, next))
    }

    pub fn update(&mut self, progress: Progress<'_>) {
        let now_ms = progress.now_ms;
        let passed = self.now_ms.map_or(0.0, |last| (now_ms - last).max(0.0));
        self.now_ms = Some(now_ms);
        for (_, age) in &mut self.moments {
            *age += passed;
        }
        self.moments.retain(|(_, age)| *age < Moment::SHOWN_MS);
        if self.ended {
            return;
        }
        for (contestant, &raw) in self.contestants.iter_mut().zip(progress.scores) {
            let gained = (raw - contestant.raw) as f64;
            contestant.raw = raw;
            if contestant.out {
                continue;
            }
            let mut factor = contestant.factor * contestant.entrant.handicap;
            if self.mode == Mode::LinePoints {
                factor *= f64::from(contestant.bar.value()) / 100.0;
            }
            contestant.points = (contestant.points + gained * factor).clamp(0.0, MAX_POINTS);
        }
        for &(singer, share) in progress.lines {
            self.finish_line(singer, share);
        }
        // Within a line the lead can change with every note, and the ink would flicker.
        let first = self.contestants.first().map(|c| c.lines);
        if !progress.lines.is_empty() && self.contestants.iter().all(|c| Some(c.lines) == first) {
            self.leader = self.ahead();
        }
        match self.mode {
            Mode::ScoreSwap => self.swap(now_ms),
            Mode::BattleLines => self.check_bars(),
            Mode::ThousandMarks => self.give_marks(),
            Mode::Handicap5000 | Mode::Handicap1000 => self.slow_down(),
            Mode::Behind1000 => self.drop_stragglers(),
            _ => {}
        }
        self.check_end();
    }

    fn moment(&mut self, moment: Moment) {
        self.moments.push((moment, 0.0));
    }

    fn finish_line(&mut self, singer: usize, share: f64) {
        let Some(contestant) = self.contestants.get_mut(singer) else {
            return;
        };
        contestant.lines += 1;
        if contestant.out {
            return;
        }
        contestant.bar.line(share);
        if self.mode == Mode::PitchPerfect && contestant.bar.value() >= Bar::FULL {
            contestant.bar = Bar(0);
            contestant.marks += 1;
            self.moment(Moment::Hit(singer));
        }
    }

    /// Battle Lines: the mark rises after 2/5 and after 2/3 of the lines.
    fn check_bars(&mut self) {
        let lines = self.contestants.iter().map(|c| c.lines).max().unwrap_or(0);
        let limit = if lines * 3 >= self.total_lines * 2 {
            75
        } else if lines * 5 >= self.total_lines * 2 {
            50
        } else {
            20
        };
        if limit > self.limit && self.total_lines > 0 {
            self.limit = limit;
            self.moment(Moment::Raised);
        }
        for singer in 0..self.contestants.len() {
            // Only a line that is over is judged by the new mark.
            let contestant = &self.contestants[singer];
            if !contestant.out && contestant.lines == lines && contestant.bar.value() <= self.limit
            {
                self.dismiss(singer);
            }
        }
    }

    fn dismiss(&mut self, singer: usize) {
        let contestant = &mut self.contestants[singer];
        contestant.out = true;
        contestant.out_after = contestant.lines;
        self.moment(Moment::Out(singer));
    }

    fn swap(&mut self, now_ms: f64) {
        const SHORTEST_MS: f64 = 12_000.0;
        const LONGEST_MS: f64 = 40_000.0;
        let mut pause = || self.rng.uniform(SHORTEST_MS, LONGEST_MS);
        let Some(due) = self.next_swap_ms else {
            self.next_swap_ms = Some(now_ms + pause());
            return;
        };
        // A skipped break must not make up for all the time in it.
        if now_ms < due {
            return;
        }
        self.next_swap_ms = Some(now_ms + pause());
        let count = self.contestants.len();
        if count < 2 {
            return;
        }
        let first = self.rng.below(count);
        let second = (first + 1 + self.rng.below(count - 1)) % count;
        let points = self.contestants[first].points;
        self.contestants[first].points = self.contestants[second].points;
        self.contestants[second].points = points;
        self.moment(Moment::Swapped);
    }

    fn give_marks(&mut self) {
        while self.next_mark <= MAX_POINTS {
            let best = self.best();
            if best < self.next_mark {
                return;
            }
            for singer in 0..self.contestants.len() {
                if self.contestants[singer].points == best {
                    self.contestants[singer].marks += 1;
                    self.moment(Moment::Mark(singer));
                }
            }
            self.next_mark += 1_000.0;
        }
    }

    fn slow_down(&mut self) {
        let slowed = |c: &Contestant| c.factor < 1.0;
        if self.mode == Mode::Handicap5000 && self.contestants.iter().any(slowed) {
            return;
        }
        let best = self.best();
        for singer in 0..self.contestants.len() {
            let points = self.contestants[singer].points;
            let due = match self.mode {
                Mode::Handicap5000 => points >= 5_000.0 && points == best,
                _ => points - self.best_except(singer) >= 1_000.0,
            };
            if due && !slowed(&self.contestants[singer]) {
                self.contestants[singer].factor = 0.9;
                self.moment(Moment::Slower(singer));
            }
        }
    }

    fn drop_stragglers(&mut self) {
        let best = self.best();
        for singer in 0..self.contestants.len() {
            let contestant = &self.contestants[singer];
            if !contestant.out && best - contestant.points > 1_000.0 {
                self.dismiss(singer);
            }
        }
    }

    /// The highest points of those who are still in.
    fn best(&self) -> f64 {
        self.best_except(usize::MAX)
    }

    fn best_except(&self, singer: usize) -> f64 {
        let rivals = self.contestants.iter().enumerate();
        rivals
            .filter(|(i, c)| *i != singer && !c.out)
            .map(|(_, c)| c.points)
            .fold(0.0, f64::max)
    }

    /// Who has more points than everybody else, with those of the songs before.
    fn ahead(&self) -> Option<usize> {
        let points = |singer: usize| self.contestants[singer].points() + self.before[singer];
        let singers = || 0..self.contestants.len();
        singers().find(|&own| singers().all(|other| other == own || points(own) > points(other)))
    }

    fn check_end(&mut self) {
        let best = self.best();
        if let Some(goal) = self.mode.goal() {
            if best >= goal {
                // In one and the same moment the higher score was first.
                for contestant in &mut self.contestants {
                    contestant.won = contestant.points == best;
                }
                self.ended = true;
            }
        }
        if let Some(lead) = self.mode.lead() {
            for singer in 0..self.contestants.len() {
                if self.contestants[singer].points - self.best_except(singer) >= lead {
                    self.ended = true;
                }
            }
        }
        self.ended |= match self.mode {
            Mode::LineBonus => best >= self.secret,
            Mode::BattleLines | Mode::Behind1000 => {
                self.contestants.iter().filter(|c| !c.out).count() <= 1
            }
            _ => false,
        };
    }

    /// The result of the round, at the end of the song or wherever it stopped.
    pub fn verdict(&self) -> Verdict {
        let all = &self.contestants;
        // What the winner has more of. Whoever may not win has nothing.
        let strength = |singer: usize| -> Option<i64> {
            let c = &all[singer];
            let points = c.points();
            let floor = self.mode.floor().unwrap_or(0.0) as i64;
            match self.mode {
                Mode::PitchPerfect | Mode::ThousandMarks => {
                    (c.marks > 0).then_some(i64::from(c.marks))
                }
                Mode::LineBonus => Some(i64::from(c.bar.value())),
                Mode::BattleLines => (!c.out).then_some(1),
                Mode::Behind1000 => (!c.out).then_some(points),
                Mode::Secret5000 | Mode::Reach7000 => (points >= floor).then_some(1),
                Mode::AtMost3000 => (points > 0 && points <= 3_000).then_some(points),
                Mode::WinBy500 => {
                    let second = self.best_except(singer).round() as i64;
                    (points - second >= WIN_BY).then_some(points)
                }
                _ if self.mode.goal().is_some() => c.won.then_some(points),
                _ => (points >= floor).then_some(points),
            }
        };
        let strengths: Vec<_> = (0..all.len()).map(strength).collect();
        let best = strengths.iter().flatten().max().copied();
        let winners: Vec<_> = strengths
            .iter()
            .map(|own| own.is_some() && *own == best)
            .collect();
        let counts_marks = matches!(self.mode, Mode::PitchPerfect | Mode::ThousandMarks);
        let scores: Vec<_> = all
            .iter()
            .map(|c| match self.mode {
                Mode::PitchPerfect => (i64::from(c.marks) * 1_000).min(MAX_POINTS as i64),
                _ => c.points(),
            })
            .collect();
        // Behind the winners: who may still win, then whoever has more points.
        let order: Vec<_> = (0..all.len())
            .map(|i| match (winners[i], self.mode) {
                (true, _) => (2, 0),
                (_, Mode::BattleLines) => (0, all[i].out_after as i64),
                // Without a valid score, less above the limit is better, and
                // silence comes last.
                (_, Mode::AtMost3000) if strengths[i].is_none() => match scores[i] {
                    0 => (0, i64::MIN),
                    score => (0, -score),
                },
                (_, Mode::LineBonus) => (1, i64::from(all[i].bar.value())),
                (_, Mode::ThousandMarks) => (1, i64::from(all[i].marks)),
                _ => (i32::from(strengths[i].is_some()), scores[i]),
            })
            .collect();
        let ranks = order
            .iter()
            .map(|own| 1 + order.iter().filter(|other| *other > own).count())
            .collect();
        Verdict {
            mode: self.mode,
            winners,
            ranks,
            scores,
            marks: counts_marks.then(|| all.iter().map(|c| c.marks).collect()),
            strengths,
            unchanged: self.mode.promises_records()
                && !self.ended
                && all.iter().all(|c| c.entrant.handicap == 1.0 && !c.out),
        }
    }
}

impl Contestant {
    pub fn points(&self) -> i64 {
        self.points.round() as i64
    }
}

/// How a round ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    pub mode: Mode,
    /// Nobody, one, or several who share it.
    pub winners: Vec<bool>,
    /// Place of everybody from 1 on; equal results share one.
    pub ranks: Vec<usize>,
    /// Points for the table.
    pub scores: Vec<i64>,
    /// Hits or thousand marks, for the modes that count them.
    pub marks: Option<Vec<u32>>,
    /// What decided the mode: points, hits, marks or the bar. Nothing for whoever did not
    /// fulfill its rule.
    pub strengths: Vec<Option<i64>>,
    /// The mode and the outcome of the round allow individual song records.
    pub unchanged: bool,
}

impl Verdict {
    /// The plain rule for scores that are known already.
    pub fn of_scores(mode: Mode, scores: &[i64]) -> Self {
        let entrants = vec![Entrant::default(); scores.len()];
        let mut referee = Referee::new(mode, &entrants, 0, 0);
        referee.update(Progress {
            scores,
            ..Default::default()
        });
        referee.verdict()
    }

    pub fn nobody_won(&self) -> bool {
        !self.winners.contains(&true)
    }

    /// How singer `a` did against singer `b`, whoever else sang in the round.
    ///
    /// Where points are compared, a difference below `margin` is a draw. `by_score` asks
    /// for nothing but the points, whatever the rule of the mode is.
    pub fn versus(&self, a: usize, b: usize, margin: i64, by_score: bool) -> Versus {
        let points = self.scores[a] - self.scores[b];
        if by_score {
            return Versus::of(points, margin);
        }
        if self.mode == Mode::WinBy500 {
            // Whoever leads nobody by enough has not fulfilled the rule.
            return match points.abs() >= WIN_BY {
                true => Versus::of(points, 0),
                false => Versus::Neither,
            };
        }
        let margin = match self.mode.decided_by_points() {
            true => margin,
            false => 0,
        };
        match (self.strengths[a], self.strengths[b]) {
            (Some(a), Some(b)) => Versus::of(a - b, margin),
            (Some(_), None) => Versus::Beats,
            (None, Some(_)) => Versus::Loses,
            (None, None) => Versus::Neither,
        }
    }
}

/// Points below which two singers of the Challenge draw. In Teams, in Tic Tac Toe and in
/// the Tournament every point counts.
pub const DRAW_MARGIN: i64 = 50;

/// How two singers of a round did against each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Versus {
    Beats,
    Draw,
    Loses,
    /// Neither fulfilled the rule of the mode, so both have lost.
    Neither,
}

impl Versus {
    /// A lead of so many. Without a lead it is always a draw.
    fn of(lead: i64, margin: i64) -> Self {
        match lead {
            _ if lead == 0 || lead.abs() < margin => Self::Draw,
            1.. => Self::Beats,
            _ => Self::Loses,
        }
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
