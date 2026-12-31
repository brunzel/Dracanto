//! Mic test / channel-assignment model: the players pick an input device +
//! channel, with live pitch feedback state. Pure logic, headless-testable;
//! the executable owns capture and rendering.

use std::collections::VecDeque;

use rsing_platform::mic::{assign_inputs, Assignments, DeviceSpec, MicState, MAX_PLAYERS};

/// One player's routing: (device name, channel index). Device names (not
/// indices) survive renumbering between sessions.
pub type Assignment = (String, i64);

/// What Left/Right changes on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MicField {
    #[default]
    Channel,
    Gate,
    Delay,
    PictureOffset,
}

impl MicField {
    /// Tab walks through the fields.
    pub fn next(self) -> Self {
        match self {
            Self::Channel => Self::Gate,
            Self::Gate => Self::Delay,
            Self::Delay => Self::PictureOffset,
            Self::PictureOffset => Self::Channel,
        }
    }
}

/// The catalog key of the short notice for a microphone without a voice. A
/// muted one is named, because the singer can change that at once.
pub fn mic_notice(state: MicState) -> Option<&'static str> {
    match state {
        MicState::Works => None,
        MicState::Muted => Some("Microphone is muted"),
        MicState::Failed => Some("Microphone not working"),
        MicState::Off => Some("Phone microphone is off"),
        MicState::Away => Some("Phone not connected"),
    }
}

/// What to do about a phone without a voice while the song waits.
pub const PHONE_HELP: &str =
    "Continue when the phone is back, or choose another microphone in the settings.";

/// What to do about [`MicState::Muted`].
pub const MUTED_HELP: &str = "Only silence arrives. Check the mute switch on the microphone, and the input volume and microphone permission in the system settings.";

/// How loud a voice is: 0 at the noise gate, 1 for loud singing.
pub fn level_fraction(level_db: f64, gate_db: f64) -> f32 {
    const LOUD_DB: f64 = -10.0;
    ((level_db - gate_db) / (LOUD_DB - gate_db)).clamp(0.0, 1.0) as f32
}

/// The time that the singing screen draws. A television shows the picture
/// later than the loudspeaker plays the sound, so the picture runs ahead of
/// the song clock by `offset_ms`. Scoring never uses this time.
pub fn picture_time_ms(clock_ms: f64, offset_ms: i64) -> f64 {
    clock_ms + offset_ms as f64
}

/// The time that the player hears. A picture that is late does not change it,
/// but with a negative offset it is the sound that arrives later.
pub fn heard_time_ms(clock_ms: f64, offset_ms: i64) -> f64 {
    clock_ms + offset_ms.min(0) as f64
}

/// Distance between two clicks of the picture offset test.
pub const OFFSET_TEST_MS: f64 = 1000.0;
/// Position of the click within that distance.
pub const OFFSET_CLICK_MS: f64 = 500.0;

/// Brightness of the test disc, 1 exactly at the click and then fading. With
/// `reduced` motion it only switches on and off.
pub fn offset_flash(picture_ms: f64, reduced: bool) -> f32 {
    const HOLD_MS: f64 = 90.0;
    const FADE_MS: f64 = 260.0;
    let since = (picture_ms - OFFSET_CLICK_MS).rem_euclid(OFFSET_TEST_MS);
    if since < HOLD_MS {
        1.0
    } else if reduced {
        0.0
    } else {
        (1.0 - (since - HOLD_MS) / FADE_MS).max(0.0) as f32
    }
}

/// How fast a level falls after a loud block, in dB per block.
const LEVEL_FALL_DB: f64 = 4.0;

/// A proposed transfer. Until confirmed, neither the routing nor the saved
/// choices change. Older settings can have several owners of one input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MicTransfer {
    pub input: Assignment,
    pub player: usize,
    pub owners: Vec<usize>,
}

/// Mic test screen state.
pub struct PitchTestState {
    /// The input-capable devices that are connected now.
    pub devices: Vec<DeviceSpec>,
    /// Those that nobody wants to see elsewhere. The page shows them behind the others.
    pub hidden: Vec<DeviceSpec>,
    /// Browsing a hidden device or moving past a declined channel.
    looking_at: Option<Assignment>,
    transfer: Option<MicTransfer>,
    default_index: Option<usize>,
    /// What the user chose, per player. Choices for devices that are not
    /// connected now stay until they are replaced.
    saved: Assignments,
    /// Local channels that a phone can temporarily cover.
    seats: Assignments,
    /// The input that serves each player: the choice, or a free input.
    assignment: Vec<Assignment>,
    /// Currently selected player (0-based).
    pub current: usize,
    pub field: MicField,
    /// Last detected pitch per player (None = silence in the last block).
    pub pitches: Vec<Option<f64>>,
    /// Last ever-detected pitch per player (shown dimmed during silence).
    pub last_pitches: Vec<Option<f64>>,
    /// Input level per player in dB below full scale.
    pub levels: Vec<f64>,
    /// How the microphone of every player does.
    pub mics: Vec<MicState>,
}

impl PitchTestState {
    /// `default_index` is the system's default device.
    pub fn new(
        saved: &Assignments,
        devices: Vec<DeviceSpec>,
        default_index: Option<usize>,
    ) -> Self {
        let mut state = PitchTestState {
            devices,
            hidden: Vec::new(),
            looking_at: None,
            transfer: None,
            default_index,
            saved: saved.clone(),
            seats: Assignments::new(),
            assignment: Vec::new(),
            current: 0,
            field: MicField::default(),
            pitches: vec![None; MAX_PLAYERS],
            last_pitches: vec![None; MAX_PLAYERS],
            levels: vec![rsing_pitch::LEVEL_FLOOR_DB; MAX_PLAYERS],
            mics: vec![MicState::Works; MAX_PLAYERS],
        };
        state.assign();
        state
    }

    /// Take over a new search. The choices stay, whether their devices are
    /// connected or not.
    pub fn update_devices(&mut self, devices: Vec<DeviceSpec>, default_index: Option<usize>) {
        self.devices = devices;
        self.default_index = default_index;
        self.assign();
    }

    /// The connected devices that are hidden.
    pub fn update_hidden(&mut self, hidden: Vec<DeviceSpec>) {
        if self.looking_at.as_ref().is_some_and(|(name, _)| {
            self.hidden.iter().any(|d| d.name == *name) && !hidden.iter().any(|d| d.name == *name)
        }) {
            self.looking_at = None;
        }
        self.hidden = hidden;
        self.looking_at = self.looking_at.take().filter(|(name, _)| {
            self.devices
                .iter()
                .chain(&self.hidden)
                .any(|d| d.name == *name)
        });
    }

    /// The row that Up/Down stands on: the device of the player, or a hidden one behind
    /// all others.
    pub fn focused_row(&self) -> Option<usize> {
        let own = self.assignment_for(self.current).0;
        let place = |list: &[DeviceSpec], name: &str| list.iter().position(|d| d.name == name);
        match &self.looking_at {
            Some((name, _)) => place(&self.devices, name)
                .or_else(|| place(&self.hidden, name).map(|at| self.devices.len() + at)),
            None => place(&self.devices, &own),
        }
    }

    /// The device in a row and whether it is hidden. Phones are not hidden, they can be
    /// removed.
    pub fn hideable(&self, row: usize) -> Option<(&str, bool)> {
        let hidden = row.checked_sub(self.devices.len());
        let device = match hidden {
            Some(row) => self.hidden.get(row),
            None => self.devices.get(row).filter(|device| !device.remote),
        };
        device.map(|device| (device.name.as_str(), hidden.is_some()))
    }

    /// The choices as they are now. A phone may have come, gone or decided something.
    pub fn follow(&mut self, saved: &Assignments, seats: &Assignments) {
        if self.saved != *saved || self.seats != *seats {
            self.saved = saved.clone();
            self.seats = seats.clone();
            self.assign();
        }
    }

    fn assign(&mut self) {
        let inputs = assign_inputs(MAX_PLAYERS, &self.saved, &self.devices, self.default_index);
        let name = |index| {
            let device = self.devices.iter().find(|d| d.index == index);
            device.map(|d| d.name.clone()).unwrap_or_default()
        };
        let assignment = |input: Option<_>| {
            input.map_or_else(Default::default, |(index, channel)| {
                (name(index), channel as i64)
            })
        };
        let next: Vec<_> = inputs.into_iter().map(assignment).collect();
        for (i, (old, new)) in self.assignment.iter().zip(&next).enumerate() {
            if old != new {
                self.pitches[i] = None;
                self.last_pitches[i] = None;
                self.levels[i] = rsing_pitch::LEVEL_FLOOR_DB;
            }
        }
        self.assignment = next;
        // A device may have disappeared or a phone may have changed owner.
        if let Some(request) = &self.transfer {
            let (name, channel) = &request.input;
            let present = self
                .devices
                .iter()
                .any(|d| d.name == *name && (*channel as usize) < d.max_input_channels);
            if !present || self.owners(&request.input) != request.owners {
                self.transfer = None;
            }
        }
    }

    /// Opening the page never saves automatic inputs. A transfer keeps
    /// unrelated singers on their existing channels.
    pub fn saved(&self) -> &Assignments {
        &self.saved
    }

    /// The input of `player`; empty without any device.
    pub fn assignment_for(&self, player: usize) -> Assignment {
        self.assignment.get(player).cloned().unwrap_or_default()
    }

    /// Keys 1 to 6: select the edited player.
    pub fn select_player(&mut self, player: usize) {
        self.transfer = None;
        self.current = player.min(MAX_PLAYERS - 1);
        self.looking_at = None;
    }

    pub fn transfer(&self) -> Option<&MicTransfer> {
        self.transfer.as_ref()
    }

    fn owners(&self, input: &Assignment) -> Vec<usize> {
        (0..self.assignment.len())
            .filter(|&i| {
                i != self.current
                    && (self.assignment[i] == *input
                        || self.saved.get(&(i as i64)) == Some(input)
                        || self.seats.get(&(i as i64)) == Some(input))
            })
            .collect()
    }

    /// Only confirmed transfers leave an explicitly empty channel in the map.
    pub fn resolve_transfer(&mut self, accept: bool) -> Option<MicTransfer> {
        let request = self.transfer.take()?;
        if !accept {
            // Continue navigating from here, so the next key can reach a free
            // channel beyond a busy one, even when the player has no input.
            self.looking_at = Some(request.input);
            return None;
        }
        self.looking_at = None;
        let before = self.assignment.clone();
        for &player in &request.owners {
            self.saved.insert(player as i64, Assignment::default());
        }
        self.saved
            .insert(request.player as i64, request.input.clone());
        self.assign();
        // The released channel can be earlier in the automatic order. Keep
        // unrelated singers on their existing microphones if they would move.
        let mut changed = false;
        for (i, input) in before.iter().enumerate() {
            if input.0.is_empty() || input == &self.assignment[i] || before[..i].contains(input) {
                continue;
            }
            if let std::collections::btree_map::Entry::Vacant(slot) = self.saved.entry(i as i64) {
                slot.insert(input.clone());
                changed = true;
            }
        }
        if changed {
            self.assign();
        }
        Some(request)
    }

    fn cursor(&self) -> Assignment {
        self.looking_at
            .clone()
            .unwrap_or_else(|| self.assignment_for(self.current))
    }

    /// Give the selected player an input. Returns true when the choice is new
    /// (the caller saves it).
    fn choose(&mut self, device: usize, channel: i64) -> bool {
        let Some(spec) = self.devices.get(device) else {
            return false;
        };
        let last = spec.max_input_channels as i64 - 1;
        if last < 0 {
            return false;
        }
        let new = (spec.name.clone(), channel.clamp(0, last));
        if self.transfer.is_some() {
            return false;
        }
        self.looking_at = None;
        let owners = self.owners(&new);
        if !owners.is_empty() {
            self.transfer = Some(MicTransfer {
                input: new,
                player: self.current,
                owners,
            });
            return false;
        }
        let old = self.saved.insert(self.current as i64, new.clone());
        self.assign();
        old != Some(new)
    }

    /// Up/Down: cycle the selected player's device; the channel clamps to
    /// the new device's capability. Behind the devices come the hidden ones, which are
    /// only looked at.
    pub fn move_device(&mut self, delta: i32) -> bool {
        let count = self.devices.len() + self.hidden.len();
        if count == 0 || self.transfer.is_some() {
            return false;
        }
        let row = self.focused_row();
        if count == 1 && !self.devices.is_empty() && row.is_some() && self.looking_at.is_none() {
            return false;
        }
        let channel = self.cursor().1;
        let row = row.map_or(0, |i| {
            (i as i64 + delta as i64).rem_euclid(count as i64) as usize
        });
        let hidden = row.checked_sub(self.devices.len());
        self.looking_at = hidden.and_then(|at| Some((self.hidden.get(at)?.name.clone(), channel)));
        hidden.is_none() && self.choose(row, channel)
    }

    /// Direct device/channel selection from a rendered mouse target.
    pub fn select_input(&mut self, index: usize, channel: Option<usize>) -> bool {
        if self.transfer.is_some() {
            return false;
        }
        let hidden = index.checked_sub(self.devices.len());
        let channel = channel.map_or(self.assignment_for(self.current).1, |c| c as i64);
        self.looking_at = hidden.and_then(|at| Some((self.hidden.get(at)?.name.clone(), channel)));
        self.choose(index, channel)
    }

    /// Left/Right: cycle the channel within the device (no-op on mono
    /// devices).
    pub fn move_channel(&mut self, delta: i32) -> bool {
        let (name, channel) = self.cursor();
        let Some(index) = self.devices.iter().position(|d| d.name == name) else {
            return false;
        };
        let channels = self.devices[index].max_input_channels as i64;
        if channels <= 1 {
            return false;
        }
        self.choose(index, (channel + delta as i64).rem_euclid(channels))
    }

    /// Take over what was heard in a fresh block. Between two blocks the last
    /// values stay: the screen draws more often than the microphone delivers.
    pub fn observe(&mut self, player: usize, pitch: Option<f64>, level_db: f64) {
        if player >= self.pitches.len() {
            return;
        }
        self.pitches[player] = pitch;
        if pitch.is_some() {
            self.last_pitches[player] = pitch;
        }
        self.levels[player] = level_db.max(self.levels[player] - LEVEL_FALL_DB);
    }

    /// Note which microphones deliver nothing.
    pub fn observe_mics(&mut self, mics: &[MicState]) {
        for (player, &mic) in mics.iter().enumerate().take(self.mics.len()) {
            self.mics[player] = mic;
            if mic != MicState::Works {
                // An old note must not hide that nothing arrives any more.
                self.pitches[player] = None;
                self.last_pitches[player] = None;
                self.levels[player] = rsing_pitch::LEVEL_FLOOR_DB;
            }
        }
    }

    /// The pitch to display: the live one, else the last detected (dimmed).
    pub fn shown_pitch(&self, player: usize) -> (Option<f64>, bool) {
        let p = self
            .pitches
            .get(player)
            .copied()
            .flatten()
            .or_else(|| self.last_pitches.get(player).copied().flatten());
        let stale = self.pitches.get(player).copied().flatten().is_none();
        (p, stale)
    }
}

/// What a singer has sung in the last seconds, to draw it as a line.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// Time and pitch, the oldest first.
    heard: VecDeque<(f64, Option<f64>)>,
}

impl Trace {
    pub const LENGTH_MS: f64 = 5_000.0;
    /// Semitones from the lower to the upper edge, unless somebody sings more.
    const SPAN: f64 = 14.0;
    /// A longer pause ends the line.
    const PAUSE_MS: f64 = 150.0;

    pub fn push(&mut self, at_ms: f64, pitch: Option<f64>) {
        self.heard.push_back((at_ms, pitch));
        let old = |heard: &(f64, _)| at_ms - heard.0 > Self::LENGTH_MS;
        while self.heard.front().is_some_and(old) {
            self.heard.pop_front();
        }
    }

    /// The pitch that is sung now.
    pub fn pitch(&self, now_ms: f64) -> Option<f64> {
        let &(at_ms, pitch) = self.heard.back()?;
        pitch.filter(|_| now_ms - at_ms < 500.0)
    }

    /// Lines within a square: 0 to 1 from left to right, now being right, and from the
    /// upper to the lower edge.
    pub fn lines(&self, now_ms: f64) -> Vec<Vec<(f32, f32)>> {
        let shown = |at_ms: f64| now_ms - at_ms <= Self::LENGTH_MS;
        let sung = self.heard.iter().filter(|(at_ms, _)| shown(*at_ms));
        let sung: Vec<_> = sung
            .filter_map(|(at_ms, pitch)| Some((*at_ms, (*pitch)?)))
            .collect();
        let low = sung.iter().fold(f64::INFINITY, |low, s| low.min(s.1));
        let high = sung.iter().fold(f64::NEG_INFINITY, |high, s| high.max(s.1));
        let span = (high - low + 2.0).max(Self::SPAN);
        let top = (low + high + span) / 2.0;
        let mut lines: Vec<Vec<(f32, f32)>> = Vec::new();
        let mut last_ms = f64::NEG_INFINITY;
        for (at_ms, pitch) in sung {
            if at_ms - last_ms > Self::PAUSE_MS {
                lines.push(Vec::new());
            }
            last_ms = at_ms;
            let x = 1.0 - (now_ms - at_ms) / Self::LENGTH_MS;
            let point = (x.clamp(0.0, 1.0) as f32, ((top - pitch) / span) as f32);
            lines.last_mut().expect("one begins above").push(point);
        }
        lines
    }
}

/// Live pitch and level for a singer who is testing an input before the song.
/// Each unvoiced pause starts a new line. A noise may still move the level bar.
pub(crate) fn draw_signal(
    list: &mut rsing_render::DrawList,
    field: rsing_render::Rect,
    scale: f32,
    color: rsing_render::Color,
    level: f32,
    sung: &[Vec<(f32, f32)>],
) {
    let edge = 7.0 * scale;
    let left = field.x + edge;
    let width = field.w - 2.0 * edge;
    let floor = field.bottom() - 6.0 * scale;
    let height = field.h - 2.0 * edge - 5.0 * scale;
    let bar = 3.0 * scale;
    list.rrect(left, floor, width, bar, bar / 2.0, color.with_alpha(0.18));
    let meter = width * level.clamp(0.0, 1.0);
    if meter > 0.0 {
        list.rrect(left, floor, meter, bar, bar / 2.0, color);
    }
    let at = |(x, y): (f32, f32)| (left + x * width, field.y + edge + y * height);
    for line in sung {
        for step in line.windows(2) {
            let ((x0, y0), (x1, y1)) = (at(step[0]), at(step[1]));
            list.line(x0, y0, x1, y1, 2.5 * scale, color);
        }
    }
}

/// Color bucket for the cents display: green within 10 cents, gold within 25,
/// red beyond.
pub fn cents_bucket(cents: f64) -> u8 {
    let a = cents.abs();
    if a <= 10.0 {
        0
    } else if a <= 25.0 {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_microphone_graphs_keep_pauses_and_levels_within_the_card() {
        use rsing_render::{DrawList, Rect, ACCENT};
        let mut list = DrawList::new();
        let card = Rect::new(80.0, 200.0, 156.0, 42.0);
        let sung = [
            vec![(0.0, 1.0), (0.25, 0.0)],
            vec![(0.75, 0.25), (1.0, 0.1)],
        ];
        draw_signal(&mut list, card, 1.0, ACCENT, 1.5, &sung);
        assert_eq!(list.items.len(), 4, "track, level and two separate curves");
        for item in &list.items {
            let [x, y, w, h] = item.pos_size;
            assert!(x >= card.x && y >= card.y && x + w <= card.right() && y + h <= card.bottom());
        }
        list.items.clear();
        draw_signal(&mut list, card, 1.0, ACCENT, 0.0, &[]);
        assert_eq!(list.items.len(), 1, "no voice and no input level");
    }

    #[test]
    fn a_trace_breaks_at_pauses_and_forgets_what_is_old() {
        let mut trace = Trace::default();
        assert!(trace.lines(0.0).is_empty() && trace.pitch(0.0).is_none());
        for (at_ms, pitch) in [(0.0, 5.0), (3_000.0, 0.0), (3_100.0, 2.0), (4_000.0, 30.0)] {
            trace.push(at_ms, Some(pitch));
        }
        trace.push(4_100.0, None);
        assert_eq!(trace.pitch(4_100.0), None);
        let lines = trace.lines(5_500.0);
        let lengths: Vec<_> = lines.iter().map(Vec::len).collect();
        assert_eq!(lengths, [2, 1], "the first note is too old");
        assert_eq!(lines[0][0].0, 0.5);
        let heights: Vec<_> = lines.iter().flatten().map(|point| point.1).collect();
        assert!(
            heights.iter().all(|y| (0.0..=1.0).contains(y)),
            "{heights:?}"
        );
        assert!(
            heights[0] > heights[1] && heights[1] > heights[2],
            "high is up"
        );
        trace.push(20_000.0, Some(1.0));
        assert_eq!(trace.heard.len(), 1);
        assert_eq!(trace.pitch(20_100.0), Some(1.0));
    }
    use std::collections::BTreeMap;

    fn device(name: &str, index: usize, channels: usize) -> DeviceSpec {
        DeviceSpec {
            index,
            name: name.into(),
            max_input_channels: channels,
            remote: false,
        }
    }

    fn devices() -> Vec<DeviceSpec> {
        vec![device("USB Mic", 0, 2), device("Built-in", 1, 1)]
    }

    fn one_player() -> Assignments {
        (1..MAX_PLAYERS as i64)
            .map(|i| (i, Assignment::default()))
            .collect()
    }

    #[test]
    fn a_phone_cannot_hide_a_reserved_channel_from_confirmation() {
        let mut seats = one_player();
        seats.insert(0, ("USB Mic".into(), 0));
        let mut live = seats.clone();
        live.insert(0, ("Phone".into(), 0));
        let mut devices = devices();
        devices.push(DeviceSpec {
            remote: true,
            ..device("Phone", 2, 1)
        });
        let mut state = PitchTestState::new(&live, devices, None);
        state.follow(&live, &seats);
        state.select_player(1);
        assert!(!state.select_input(0, Some(0)));
        assert_eq!(state.transfer().unwrap().owners, [0]);
        state.resolve_transfer(false);
        assert_eq!(state.saved(), &live);
    }

    #[test]
    fn a_transfer_still_asks_about_every_owner_in_older_settings() {
        let camera = ("Built-in".to_owned(), 0);
        let mut saved = one_player();
        saved.insert(1, camera.clone());
        saved.insert(2, camera.clone());
        let mut state = PitchTestState::new(&saved, devices(), None);
        assert_eq!(state.assignment_for(2), Assignment::default());
        assert!(!state.select_input(1, Some(0)));
        assert_eq!(state.transfer().unwrap().owners, [1, 2]);
        state.resolve_transfer(false);
        assert_eq!(state.saved(), &saved);
        state.select_player(1);
        assert!(state.select_input(0, Some(1)));
        assert_eq!(state.assignment_for(2), camera);
    }

    #[test]
    fn a_channel_transfer_requires_consent_and_leaves_the_previous_owner_silent() {
        let saved = (3..MAX_PLAYERS as i64)
            .map(|p| (p, Assignment::default()))
            .collect();
        let mut st = PitchTestState::new(&saved, devices(), None);
        let before = st.assignment.clone();
        assert!(!st.move_channel(1));
        assert_eq!(st.transfer().unwrap().owners, [2]);
        assert_eq!(st.assignment, before);
        assert_eq!(st.saved(), &saved);
        assert!(st.resolve_transfer(false).is_none());
        assert_eq!(st.assignment, before);
        assert!(!st.select_input(0, Some(1)));
        st.resolve_transfer(true).unwrap();
        assert_eq!(st.assignment[0], before[2]);
        assert_eq!(st.assignment[1], before[1]);
        assert_eq!(st.assignment[2], Assignment::default());
        let mut reopened = PitchTestState::new(st.saved(), devices(), Some(1));
        assert_eq!(reopened.assignment[2], Assignment::default());
        reopened.select_player(2);
        assert!(reopened.select_input(0, Some(0)));
        assert_eq!(reopened.assignment[2], before[0]);
    }

    #[test]
    fn a_pending_transfer_cannot_overwrite_a_changed_device_or_owner() {
        let mut st = PitchTestState::new(&Assignments::new(), devices(), None);
        assert!(!st.move_channel(1));
        assert!(st.transfer().is_some());
        st.update_devices(vec![device("USB Mic", 0, 1)], None);
        assert!(st.resolve_transfer(true).is_none());
        st.update_devices(devices(), None);
        assert!(!st.move_channel(1));
        let newer = Assignments::from([(1, ("USB Mic".into(), 1))]);
        st.follow(&newer, &newer);
        assert!(st.resolve_transfer(true).is_none());
        assert_eq!(st.saved(), &newer);
    }

    #[test]
    fn an_unassigned_player_can_move_past_an_occupied_channel_on_one_device() {
        let mut map = one_player();
        map.insert(0, ("USB".into(), 0));
        let mut st = PitchTestState::new(&map, vec![device("USB", 3, 2)], None);
        st.select_player(1);
        assert!(!st.move_device(1));
        assert_eq!(st.transfer().unwrap().owners, [0]);
        st.resolve_transfer(false);
        assert!(st.move_channel(1));
        assert_eq!(st.assignment[1], ("USB".into(), 1));
        assert_eq!(st.assignment[0], ("USB".into(), 0));
    }

    #[test]
    fn direct_mouse_assignment_clamps_and_ignores_stale_targets() {
        let mut state = PitchTestState::new(
            &one_player(),
            vec![device("Stereo", 0, 2), device("Mono", 1, 1)],
            None,
        );
        assert!(state.select_input(0, Some(1)));
        assert_eq!(state.assignment_for(0), ("Stereo".into(), 1));
        assert!(state.select_input(1, None));
        assert_eq!(state.assignment_for(0), ("Mono".into(), 0));
        assert!(!state.select_input(1, Some(100)));
        assert!(!state.select_input(99, None));
        state.select_player(1);
        assert_eq!(state.assignment_for(1), Assignment::default());
        assert!(state.select_input(0, Some(1)));
        assert_eq!(state.assignment_for(0), ("Mono".into(), 0));
    }

    #[test]
    fn everybody_gets_an_own_input_without_saving_it() {
        let st = PitchTestState::new(&BTreeMap::new(), devices(), Some(1));
        // The default device comes first, then the channels of the other one.
        assert_eq!(st.assignment_for(0), ("Built-in".into(), 0));
        assert_eq!(st.assignment_for(1), ("USB Mic".into(), 0));
        assert_eq!(st.assignment_for(2), ("USB Mic".into(), 1));
        // No fourth input: share the first.
        assert_eq!(st.assignment_for(3), ("Built-in".into(), 0));
        // Looking at the page is not a choice.
        assert!(st.saved().is_empty());
    }

    #[test]
    fn choices_for_absent_devices_survive_a_visit() {
        let gone = ("Gone Device".to_string(), 0);
        let mut saved = BTreeMap::new();
        saved.insert(0, gone.clone());
        saved.insert(1, ("Built-in".to_string(), 0));
        let mut st = PitchTestState::new(&saved, devices(), None);
        assert_eq!(st.assignment_for(0), ("USB Mic".into(), 0));
        assert_eq!(st.assignment_for(1), ("Built-in".into(), 0));
        st.select_player(1);
        assert!(!st.select_input(0, Some(1)));
        assert_eq!(st.resolve_transfer(true).unwrap().owners, [2]);
        assert_eq!(st.saved()[&0], gone);
        assert_eq!(st.saved()[&1], ("USB Mic".into(), 1));
        assert_eq!(st.saved()[&2], Assignment::default());
        // A new choice replaces the absent device.
        st.select_player(0);
        assert!(!st.select_input(1, None));
        st.resolve_transfer(true).unwrap();
        assert_eq!(st.saved()[&0], ("Built-in".into(), 0));
    }

    #[test]
    fn a_chosen_device_returns_when_it_is_plugged_in_again() {
        let saved = BTreeMap::from([(0, ("Late".to_string(), 0))]);
        let mut st = PitchTestState::new(&saved, devices(), Some(1));
        assert_eq!(st.assignment_for(0), ("Built-in".into(), 0));
        let mut more = devices();
        more.push(device("Late", 2, 1));
        st.update_devices(more, Some(1));
        assert_eq!(st.assignment_for(0), ("Late".into(), 0));
        st.update_devices(Vec::new(), None);
        assert_eq!(st.assignment_for(0), (String::new(), 0));
        assert_eq!(st.saved(), &saved);
    }

    #[test]
    fn hidden_devices_are_looked_at_and_never_given_to_anybody() {
        let mut st = PitchTestState::new(&BTreeMap::new(), devices(), Some(0));
        assert_eq!(st.hideable(0), Some(("USB Mic", false)));
        // The page hides the first one: the device goes from one list to the other.
        st.update_devices(vec![device("Built-in", 1, 1)], Some(0));
        st.update_hidden(vec![device("USB Mic", 0, 2)]);
        let own = ("Built-in".to_string(), 0);
        assert!((0..MAX_PLAYERS).all(|player| st.assignment_for(player) == own));
        assert_eq!(st.focused_row(), Some(0));
        assert!(!st.move_device(1), "nothing to save");
        assert_eq!((st.focused_row(), st.assignment_for(0)), (Some(1), own));
        assert_eq!(st.hideable(1), Some(("USB Mic", true)));
        assert!(st.saved().is_empty());
        st.select_player(1);
        assert_eq!(st.focused_row(), Some(0));
        assert!(!st.select_input(1, None) && st.focused_row() == Some(1));
        st.select_player(1);
        assert!(!st.move_device(-1) && st.focused_row() == Some(1));
        // It is back, and Up/Down stands on the own device again.
        st.update_devices(devices(), Some(0));
        st.update_hidden(Vec::new());
        assert_eq!(st.assignment_for(0), ("USB Mic".into(), 0));
        assert_eq!(
            st.focused_row(),
            Some(1),
            "the second player has the second device"
        );
        // With everything hidden, the page still reaches the devices.
        st.update_devices(Vec::new(), None);
        st.update_hidden(devices());
        assert!(!st.move_device(1) && st.focused_row() == Some(0));
        assert!(!st.move_device(1) && st.focused_row() == Some(1));
        let mut phone = device("Ada (iPhone)", 2, 1);
        phone.remote = true;
        st.update_devices(vec![phone], None);
        assert_eq!(st.hideable(0), None);
        let mut nothing = PitchTestState::new(&BTreeMap::new(), Vec::new(), None);
        assert!(!nothing.move_device(1) && nothing.focused_row().is_none());
    }

    #[test]
    fn device_cycling_wraps_and_clamps_channel() {
        let mut st = PitchTestState::new(&one_player(), devices(), None);
        // USB ch 1 -> next device Built-in (mono): channel clamps to 0.
        assert!(st.move_channel(1));
        assert!(st.move_device(1));
        assert_eq!(st.assignment_for(0), ("Built-in".into(), 0));
        // Cycle again wraps back to USB; the channel stays clamped at 0 and
        // is not restored.
        assert!(st.move_device(1));
        assert_eq!(st.assignment_for(0), ("USB Mic".into(), 0));
        // Backwards wraps to Built-in.
        assert!(st.move_device(-1));
        assert_eq!(st.assignment_for(0), ("Built-in".into(), 0));
    }

    #[test]
    fn channel_cycling_wraps_within_device() {
        let mut st = PitchTestState::new(&one_player(), devices(), None);
        st.select_player(0); // USB ch 0 (stereo)
        assert!(st.move_channel(1));
        assert_eq!(st.assignment_for(0), ("USB Mic".into(), 1));
        assert!(st.move_channel(1));
        assert_eq!(st.assignment_for(0), ("USB Mic".into(), 0)); // wrapped
        assert!(st.move_channel(-1));
        assert_eq!(st.assignment_for(0), ("USB Mic".into(), 1));
    }

    #[test]
    fn channel_cycling_noop_on_mono_devices() {
        let mut st = PitchTestState::new(&BTreeMap::new(), devices(), None);
        st.select_player(1); // Built-in (mono)
        assert!(!st.move_channel(1));
        assert_eq!(st.assignment_for(1), ("Built-in".into(), 0));
    }

    #[test]
    fn observe_tracks_live_and_last_pitch() {
        let mut st = PitchTestState::new(&BTreeMap::new(), devices(), None);
        st.observe(0, Some(60.0), -20.0);
        assert_eq!(st.shown_pitch(0), (Some(60.0), false), "live pitch");
        assert_eq!(st.shown_pitch(1), (None, true), "no pitch yet");
        st.observe(0, None, -70.0);
        assert_eq!(st.shown_pitch(0), (Some(60.0), true), "dimmed last pitch");
        // The level falls visibly instead of dropping at once.
        assert_eq!(st.levels[0], -24.0);
        for state in [MicState::Muted, MicState::Failed] {
            st.observe(0, Some(60.0), -20.0);
            st.observe_mics(&[state, MicState::Works]);
            assert_eq!(st.mics[0], state);
            assert_eq!(st.levels[0], rsing_pitch::LEVEL_FLOOR_DB);
            assert_eq!(st.shown_pitch(0), (None, true));
        }
        st.observe(99, Some(1.0), 0.0);
    }

    #[test]
    fn the_test_disc_lights_up_with_the_click_at_every_offset() {
        // Offset 120: the picture reaches the screen 120 ms late, so the disc
        // has to light up 120 ms before the click is heard.
        let click = 7_500.0;
        for offset in [-100, 0, 120, 300] {
            let at = |clock| offset_flash(picture_time_ms(clock, offset), false);
            let lit = click - offset as f64;
            assert_eq!(at(lit), 1.0);
            assert_eq!(at(lit - 1.0), 0.0);
            assert!((0.01..1.0).contains(&at(lit + 200.0)));
            assert_eq!(at(lit + 400.0), 0.0);
        }
        assert_eq!(offset_flash(click + 200.0, true), 0.0);
        assert_eq!(offset_flash(click + 50.0, true), 1.0);
        // Before the start of the song the time is negative, like in the count-in.
        assert_eq!(picture_time_ms(40.0, -100), -60.0);
        assert_eq!(heard_time_ms(40.0, -100), -60.0);
        assert_eq!(heard_time_ms(40.0, 100), 40.0);
    }

    #[test]
    fn cents_buckets_split_at_10_and_25() {
        assert_eq!(cents_bucket(0.0), 0);
        assert_eq!(cents_bucket(10.0), 0);
        assert_eq!(cents_bucket(10.5), 1);
        assert_eq!(cents_bucket(25.0), 1);
        assert_eq!(cents_bucket(-30.0), 2);
    }
}
