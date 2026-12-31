//! The microphone page, and the microphones that listen before a song.

use super::contest_break::{round_inputs, RoundInput};
use super::delay_test::{self, Card, DelayTest, Finding};
use super::*;
use rsing_library::{
    MIC_DELAY_STEP_MS, MIC_GATE_MAX_DB, MIC_GATE_MIN_DB, MIC_GATE_STEP_DB, PICTURE_OFFSET_MAX_MS,
    PICTURE_OFFSET_MIN_MS, PICTURE_OFFSET_STEP_MS,
};
use rsing_platform::mic::{self, InputDevices, MicCapture, MicState, MAX_PLAYERS};
use rsing_render::DANGER;
use rsing_ui::contest_screen::MicSignal;
use rsing_ui::mic_test::{self, mic_notice, MUTED_HELP, OFFSET_CLICK_MS, OFFSET_TEST_MS};
use rsing_ui::MicField;

pub(super) const SAMPLE_RATE: u32 = 44_100;
pub(super) const BLOCK_SIZE: usize = 2048;

/// Pause between two searches while a new microphone is awaited.
pub(super) const SEARCH_INTERVAL_MS: f64 = 3000.0;

/// A shorter sound may be a hand on the microphone.
const VOICE_MS: f64 = 300.0;
/// A picture that took longer counts as this much voice.
const LONGEST_VOICE_MS: f64 = 100.0;

/// Every microphone of the players is opened here, because tests must not do it.
/// The editor has a stand-in for the whole microphone instead.
pub(super) fn listen(mic: &mut MicCapture, players: usize, saved: &mic::Assignments) {
    // Phones have no device here that a test could open.
    let phone = |place| {
        let input = saved.get(&(place as i64));
        input.is_some_and(|input| mic::remote_input(&input.0).is_some())
    };
    if !cfg!(test) || (0..players).all(phone) {
        mic.start(players, saved);
    }
}

pub(super) fn search_devices() {
    if !cfg!(test) {
        mic::refresh_input_devices();
    }
}

/// Finds the pitch in the blocks of a microphone above the noise gate.
fn detector(settings: &rsing_library::Settings) -> rsing_pitch::Hybrid {
    let mut detector = rsing_pitch::Hybrid::new(SAMPLE_RATE);
    detector.silence_threshold = rsing_pitch::db_to_rms(settings.mic_gate_db as f64);
    detector
}

/// Which microphone everybody sings into. The delay belongs to the microphone,
/// so nobody's is known before this is.
#[derive(Default)]
pub(super) struct PlayerInputs([Option<mic_test::Assignment>; MAX_PLAYERS]);

impl PlayerInputs {
    /// Take over what a capture knows. A microphone that was pulled out stays
    /// the one of its player until there is another one.
    pub(super) fn note(&mut self, inputs: Vec<Option<mic_test::Assignment>>) {
        for (known, new) in self.0.iter_mut().zip(inputs) {
            if new.is_some() {
                *known = new;
            }
        }
    }

    pub(super) fn of(&self, player: usize) -> Option<&mic_test::Assignment> {
        self.0.get(player)?.as_ref()
    }

    /// The delay of everybody's microphone.
    pub(super) fn delays_ms(&self, settings: &rsing_library::Settings) -> [f64; MAX_PLAYERS] {
        std::array::from_fn(|player| phones::delay_of(settings, self.of(player)) as f64)
    }

    /// The largest delay among the first `players`. The scoring waits longer for a phone.
    pub(super) fn slowest_ms(&self, settings: &rsing_library::Settings, players: usize) -> f64 {
        let mut delays = self.delays_ms(settings);
        for (delay, input) in delays.iter_mut().zip(&self.0) {
            let phone = input.as_ref().and_then(|i| mic::remote_input(&i.0));
            if phone.is_some() {
                *delay += rsing_ui::gameplay::LATE_PITCH_MS;
            }
        }
        delays.into_iter().take(players.max(1)).fold(0.0, f64::max)
    }
}

/// The microphones of the players while they are chosen and during the
/// countdown. The song takes them over, so it starts with open inputs.
pub(super) struct SetupMic {
    mic: MicCapture,
    pub(super) states: Vec<MicState>,
    /// How loud everybody is: 0 at the noise gate, 1 for a loud voice.
    pub(super) levels: Vec<f32>,
    /// Whether anything has arrived from the microphone that everybody has now.
    pub(super) heard: Vec<bool>,
    /// What everybody sings to try the microphone.
    pub(super) traces: Vec<mic_test::Trace>,
    /// How long everybody has sung or spoken into the microphone of now.
    voiced_ms: Vec<f64>,
    traced_ms: f64,
    /// The newest sound of the microphones and the newest pitches of the phones.
    sound: Vec<Vec<f32>>,
    /// One for each player, because a detector remembers what it heard last.
    detectors: Vec<rsing_pitch::Hybrid>,
    pitches: Vec<Vec<mic::RemotePitch>>,
    inputs: Vec<Option<(String, i64)>>,
    /// A different singer on the same wired channel starts with a clean trace.
    round_singers: Vec<String>,
}

impl SetupMic {
    fn new() -> Self {
        search_devices();
        SetupMic {
            mic: MicCapture::new(SAMPLE_RATE, BLOCK_SIZE, MAX_PLAYERS),
            states: vec![MicState::Works; MAX_PLAYERS],
            levels: vec![0.0; MAX_PLAYERS],
            heard: vec![false; MAX_PLAYERS],
            traces: vec![Default::default(); MAX_PLAYERS],
            voiced_ms: vec![0.0; MAX_PLAYERS],
            traced_ms: 0.0,
            sound: Vec::new(),
            detectors: (0..MAX_PLAYERS)
                .map(|_| rsing_pitch::Hybrid::new(SAMPLE_RATE))
                .collect(),
            pitches: Vec::new(),
            inputs: Vec::new(),
            round_singers: Vec::new(),
        }
    }

    /// A state to draw, without a device behind it.
    #[cfg(test)]
    pub(super) fn sample(states: [MicState; MAX_PLAYERS], levels: [f32; MAX_PLAYERS]) -> Self {
        SetupMic {
            states: states.to_vec(),
            levels: levels.to_vec(),
            ..Self::new()
        }
    }

    fn clear_voice(&mut self, player: usize) {
        self.traces[player] = Default::default();
        self.voiced_ms[player] = 0.0;
        self.heard[player] = false;
        self.levels[player] = 0.0;
        self.detectors[player].reset();
    }

    fn update(
        &mut self,
        players: usize,
        inputs: &mic::Assignments,
        settings: &rsing_library::Settings,
    ) {
        listen(&mut self.mic, players, inputs);
        self.mic.set_gain_db(settings.singing.mic_gain_db as f64);
        self.states = self.mic.states();
        let sound = self.mic.read_available();
        let phones = self.mic.read_remote();
        self.observe(self.mic.inputs(), sound, phones, settings);
    }

    fn observe(
        &mut self,
        inputs: Vec<Option<mic_test::Assignment>>,
        mut sound: Vec<Vec<f32>>,
        mut phones: Vec<Vec<mic::RemotePitch>>,
        settings: &rsing_library::Settings,
    ) {
        // How much a level falls per block, so that it does not flicker.
        const FALL: f32 = 0.12;
        if inputs != self.inputs {
            for (player, (samples, pitches)) in sound.iter_mut().zip(&mut phones).enumerate() {
                if inputs.get(player) != self.inputs.get(player) {
                    self.clear_voice(player);
                    // This batch may still contain samples from the old routing.
                    if self.inputs.get(player).is_some_and(Option::is_some) {
                        samples.clear();
                        pitches.clear();
                    }
                }
            }
            self.inputs = inputs;
        }
        for (player, (block, pitches)) in sound.iter().zip(&phones).enumerate() {
            let sounds = block.iter().any(|sample| *sample != 0.0);
            self.heard[player] |= sounds || !pitches.is_empty();
        }
        for (player, (block, pitches)) in sound.iter().zip(&phones).enumerate() {
            let level = match pitches.last() {
                Some(newest) => newest.level_db,
                None if block.is_empty() => continue,
                None => rsing_pitch::level_db(block),
            };
            let level = mic_test::level_fraction(level, settings.mic_gate_db as f64);
            self.levels[player] = level.max(self.levels[player] - FALL);
        }
        self.sound = sound;
        self.pitches = phones;
    }

    fn round(
        &mut self,
        singers: Vec<String>,
        seats: Vec<RoundInput>,
        settings: &rsing_library::Settings,
        labels: &mut Vec<(String, bool)>,
        signals: &mut Vec<MicSignal>,
    ) {
        for (i, seat) in seats.into_iter().enumerate() {
            let mut live = false;
            let label = match seat {
                RoundInput::Waiting => (String::new(), true),
                RoundInput::Missing(problem) => (tr(problem).into(), false),
                RoundInput::Ready { source, phone } => {
                    let matches = self.inputs.get(i).and_then(Option::as_ref) == Some(&source);
                    live = matches && self.states[i] == MicState::Works;
                    if let Some(problem) = mic_notice(self.states[i]).filter(|_| matches) {
                        (tr(problem).into(), false)
                    } else if phone {
                        (tr("Phones").into(), true)
                    } else {
                        (format!("{} · {}", source.0, source.1 + 1), true)
                    }
                }
            };
            if !live || self.round_singers.get(i) != singers.get(i) {
                self.clear_voice(i);
                self.sound[i].clear();
                self.pitches[i].clear();
            }
            labels.push(label);
        }
        self.round_singers = singers;
        self.trace(settings);
        let now = mic::clock_ms();
        signals.extend((0..self.round_singers.len()).map(|i| MicSignal {
            level: self.levels[i],
            note: self.traces[i].pitch(now).map(rsing_pitch::pitch_to_note),
            sung: self.traces[i].lines(now),
        }));
    }

    /// Find out what everybody sings. Only a page that shows it needs that.
    fn trace(&mut self, settings: &rsing_library::Settings) {
        let gate = rsing_pitch::db_to_rms(settings.mic_gate_db as f64);
        let now_ms = mic::clock_ms();
        let passed_ms = (now_ms - self.traced_ms).clamp(0.0, LONGEST_VOICE_MS);
        self.traced_ms = now_ms;
        for (player, trace) in self.traces.iter_mut().enumerate() {
            for heard in self.pitches.get(player).into_iter().flatten() {
                let loud = heard.level_db >= settings.mic_gate_db as f64;
                trace.push(heard.recorded_ms, heard.pitch.filter(|_| loud));
            }
            if let Some(block) = self.sound.get(player).filter(|block| !block.is_empty()) {
                let detector = &mut self.detectors[player];
                detector.silence_threshold = gate;
                let pitch = detector.pitch(block);
                self.voiced_ms[player] += pitch.map_or(0.0, |_| passed_ms);
                trace.push(now_ms, pitch);
            }
        }
    }

    /// Whether a voice was heard from this microphone, and not only a knock.
    pub(super) fn voiced(&self, player: usize) -> bool {
        self.voiced_ms[player] >= VOICE_MS
    }

    #[cfg(test)]
    pub(super) fn give_voice(&mut self, player: usize) {
        self.voiced_ms[player] = VOICE_MS;
    }
}

/// Live mic-test session: screen state + a capture of all players opened with the
/// resolved assignments.
pub(super) struct PitchTestSession {
    pub(super) state: rsing_ui::PitchTestState,
    mic: MicCapture,
    detectors: Vec<rsing_pitch::Hybrid>,
    /// The search result that `state` shows.
    devices: Option<Arc<InputDevices>>,
    next_search_ms: f64,
    /// Plays the clicks of the picture offset while that value is chosen.
    clicks: Option<AudioPlayer>,
    /// Runs while the microphone delay is measured.
    delay_test: Option<DelayTest>,
    /// The last result, until something changes.
    finding: Option<Finding>,
}

impl PitchTestSession {
    fn new(settings: &rsing_library::Settings, inputs: &mic::Assignments) -> Self {
        let mut state = rsing_ui::PitchTestState::new(inputs, Vec::new(), None);
        state.follow(inputs, &settings.channel_map);
        PitchTestSession {
            state,
            mic: MicCapture::new(SAMPLE_RATE, BLOCK_SIZE, MAX_PLAYERS),
            detectors: (0..MAX_PLAYERS).map(|_| detector(settings)).collect(),
            devices: None,
            next_search_ms: 0.0,
            clicks: None,
            delay_test: None,
            finding: None,
        }
    }

    /// Return from the picture offset to the microphones.
    pub(super) fn show_pitch(&mut self) {
        if self.state.field == MicField::PictureOffset {
            self.state.field = MicField::Channel;
        }
    }

    /// Brightness of the test disc, `None` while the page shows the pitch.
    pub(super) fn flash(&self, settings: &rsing_library::Settings) -> Option<f32> {
        (self.state.field == MicField::PictureOffset).then(|| {
            let clock_ms = self.clicks.as_ref().map(AudioPlayer::display_ms);
            clock_ms.map_or(0.0, |ms| {
                mic_test::offset_flash(
                    mic_test::picture_time_ms(ms, settings.picture_offset_ms),
                    rsing_ui::motion::policy().reduced(),
                )
            })
        })
    }

    /// The measurement of the delay, `None` while the page shows something else. A
    /// microphone without a voice cannot be measured; the page helps with that first.
    pub(super) fn delay_card(&self) -> Option<Card<'_>> {
        let chosen = self.state.field == MicField::Delay;
        (chosen && self.can_measure())
            .then(|| Card::new(self.delay_test.as_ref(), self.finding.as_ref()))
    }

    /// The tones play, so the phones have to be quiet as well.
    pub(super) fn measures(&self) -> bool {
        self.delay_test.is_some()
    }

    fn can_measure(&self) -> bool {
        let works = self.state.mics[self.state.current] == MicState::Works;
        works && !self.input().0.is_empty()
    }

    /// The microphone of the selected player: the page changes its delay.
    fn input(&self) -> mic_test::Assignment {
        self.state.assignment_for(self.state.current)
    }

    /// Whether `player` still has this microphone, and the page shows it.
    fn shows(&self, input: &mic_test::Assignment, player: usize) -> bool {
        self.state.field == MicField::Delay
            && self.input() == *input
            && self.state.assignment_for(player) == *input
    }

    fn start_delay_test(&mut self) {
        // What was heard before does not belong to the tones.
        self.mic.keep_all(true);
        self.finding = None;
        self.delay_test = Some(DelayTest::start(self.input(), self.state.current));
    }

    fn stop_delay_test(&mut self) {
        self.mic.keep_all(false);
        self.delay_test = None;
    }

    /// Follow the measurement. Returns the microphone and its new delay at the end.
    fn run_delay_test(
        &mut self,
        pitches: &[Vec<mic::RemotePitch>],
        dt_ms: f64,
        settings: &rsing_library::Settings,
    ) -> Option<(mic_test::Assignment, i64)> {
        // A result is good for the microphone that was measured, and for no other.
        let finding = self.finding.as_ref();
        if finding.is_some_and(|f| !self.shows(&f.input, f.player)) {
            self.finding = None;
        }
        let test = self.delay_test.as_ref()?;
        let input = test.input.clone();
        // The channel still belongs to the player while a transfer is pending.
        // Do not play test tones or commit a measurement behind the dialog.
        if self.state.transfer().is_some() || !self.shows(&input, test.player) {
            self.stop_delay_test();
            return None;
        }
        let test = self.delay_test.as_mut()?;
        test.set_volume(test_volume(settings));
        let old_ms = phones::delay_of(settings, Some(&input));
        let finding = test.listen(
            &self.mic.take_all(),
            &self.mic.ages_ms(),
            pitches,
            dt_ms,
            old_ms,
        )?;
        self.stop_delay_test();
        let delay_ms = finding.delay_ms();
        self.finding = Some(finding);
        Some((input, delay_ms?))
    }

    /// Returns a newly measured delay and its microphone.
    fn update(
        &mut self,
        dt_ms: f64,
        settings: &rsing_library::Settings,
    ) -> Option<(mic_test::Assignment, i64)> {
        self.next_search_ms -= dt_ms;
        if self.next_search_ms <= 0.0 {
            self.next_search_ms = SEARCH_INTERVAL_MS;
            search_devices();
        }
        self.show_devices(mic::input_devices());
        listen(&mut self.mic, MAX_PLAYERS, self.state.saved());
        self.mic.set_gain_db(settings.singing.mic_gain_db as f64);
        for (player, block) in self.mic.read_available().iter().enumerate() {
            if !block.is_empty() {
                let pitch = self.detectors[player].pitch(block);
                let level = rsing_pitch::level_db(block);
                self.state.observe(player, pitch, level);
            }
        }
        let phones = self.mic.read_remote();
        for (player, pitches) in phones.iter().enumerate() {
            if let Some(newest) = pitches.last() {
                let loud = newest.level_db >= settings.mic_gate_db as f64;
                let pitch = newest.pitch.filter(|_| loud);
                self.state.observe(player, pitch, newest.level_db);
            }
        }
        self.state.observe_mics(&self.mic.states());
        self.run_clicks(settings);
        self.run_delay_test(&phones, dt_ms, settings)
    }

    /// Take over a new search result; `None` while the first one is running.
    fn show_devices(&mut self, devices: Option<Arc<InputDevices>>) {
        let Some(new) = devices else {
            return;
        };
        if !self.devices.as_ref().is_some_and(|d| Arc::ptr_eq(d, &new)) {
            self.state
                .update_devices(new.list.clone(), new.default_index);
            self.state.update_hidden(new.hidden.clone());
            self.devices = Some(new);
        }
    }

    fn run_clicks(&mut self, settings: &rsing_library::Settings) {
        if self.state.field != MicField::PictureOffset {
            if let Some(mut clicks) = self.clicks.take() {
                clicks.stop(None);
            }
            return;
        }
        let clicks = self.clicks.get_or_insert_with(|| {
            let mut player = AudioPlayer::new(None);
            player.load_decoded(Arc::new(click_track()));
            if !cfg!(test) {
                player.start();
            }
            player
        });
        clicks.set_volume(test_volume(settings));
        // Go back by whole seconds in the silence between two clicks.
        let position = clicks.position_ms();
        if position >= CLICKS as f64 * OFFSET_TEST_MS - 100.0 {
            clicks.seek_softly(position - (CLICKS - 1) as f64 * OFFSET_TEST_MS);
        }
    }
}

/// The tests of this page need a sound, even with the menu sounds off.
fn test_volume(settings: &rsing_library::Settings) -> f32 {
    match settings.sound_volume {
        0 => 0.6,
        percent => percent as f32 / 100.0,
    }
}

/// Clicks in one pass of the test track.
const CLICKS: usize = 10;

/// One short click per second, in the format of an ordinary song so that it
/// takes the same way to the loudspeaker.
fn click_track() -> rsing_audio::DecodedAudio {
    const CLICK_MS: f64 = 14.0;
    let rate = SAMPLE_RATE as f64;
    let frames = |ms: f64| (ms / 1000.0 * rate) as usize;
    let mut samples = vec![0.0; CLICKS * frames(OFFSET_TEST_MS) * 2];
    for click in 0..CLICKS {
        let start = click * frames(OFFSET_TEST_MS) + frames(OFFSET_CLICK_MS);
        for frame in 0..frames(CLICK_MS) {
            let t = frame as f64 / rate;
            let fade = 1.0 - frame as f64 / frames(CLICK_MS) as f64;
            let value = (t * 1800.0 * std::f64::consts::TAU).sin() * fade * fade * 0.5;
            samples[2 * (start + frame)] = value as f32;
            samples[2 * (start + frame) + 1] = value as f32;
        }
    }
    rsing_audio::DecodedAudio {
        samples,
        channels: 2,
        sample_rate: SAMPLE_RATE,
    }
}

impl App {
    /// Open the mic test screen with the saved assignments and a live
    /// capture of all players.
    pub(super) fn start_pitch_test(&mut self) {
        self.reset_dialog_focus();
        self.rest_song_mics();
        self.setup_mic = None;
        self.contest.mic_signals.clear();
        self.pitch_test = Some(PitchTestSession::new(&self.settings, &self.inputs()));
        self.game.state = AppState::PitchTest;
    }

    pub(super) fn mic_transfer_open(&self) -> bool {
        self.game.state == AppState::PitchTest
            && self
                .pitch_test
                .as_ref()
                .is_some_and(|session| session.state.transfer().is_some())
    }

    /// Cancel is the initial choice. No setting or capture changes until a
    /// confirmation, even when the channel was selected with the wheel.
    pub(super) fn mic_transfer_key(&mut self, key: KeyCode) {
        let Some(choice) = self.confirm_choice(key) else {
            return;
        };
        self.reset_dialog_focus();
        let inputs = self.inputs();
        let Some(session) = self.pitch_test.as_mut() else {
            return;
        };
        session.state.follow(&inputs, &self.settings.channel_map);
        let accept = choice == rsing_ui::ConfirmChoice::Abort;
        if let Some(request) = session.state.resolve_transfer(accept) {
            for (&seat, input) in session.state.saved() {
                if !inputs.contains_key(&seat)
                    && seat != request.player as i64
                    && !input.0.is_empty()
                {
                    self.settings.channel_map.insert(seat, input.clone());
                }
            }
            for other in request.owners {
                let seat = other as i64;
                if self.settings.channel_map.get(&seat) == Some(&request.input)
                    && inputs.get(&seat) != Some(&request.input)
                {
                    // The transfer takes the local channel, never the phone on top.
                    self.settings.channel_map.insert(seat, Default::default());
                    continue;
                }
                self.player_inputs.0[other] = None;
                self.keep_input(other as i64, Default::default());
            }
            self.keep_input(request.player as i64, request.input);
            self.save_settings();
        }
    }

    /// Keep an assignment change. The capture follows with the next frame.
    pub(super) fn save_inputs(&mut self) {
        if let Some(session) = &self.pitch_test {
            // Only this choice is new. Phones may have changed the others meanwhile.
            let place = session.state.current as i64;
            if let Some(input) = session.state.saved().get(&place).cloned() {
                self.keep_input(place, input);
                self.save_settings();
            }
        }
    }

    /// Hide the microphone in this row of the page, or show it again. A hidden one is in
    /// no other list, and nobody gets it by itself.
    pub(super) fn hide_or_show_mic(&mut self, row: usize) {
        let Some(session) = &mut self.pitch_test else {
            return;
        };
        let Some((name, hidden)) = session.state.hideable(row) else {
            return;
        };
        let name = name.to_string();
        if hidden {
            self.settings.hidden_mics.remove(&name);
        } else {
            self.settings.hidden_mics.insert(name);
        }
        // Tests share the devices of the process.
        if !cfg!(test) {
            mic::hide_inputs(&self.settings.hidden_mics);
            session.show_devices(mic::input_devices());
        }
        self.save_settings();
    }

    /// Change what Left/Right stands for on the microphone page.
    pub(super) fn change_mic_setting(&mut self, field: MicField, delta: i32) {
        let Some(session) = &mut self.pitch_test else {
            return;
        };
        session.state.field = field;
        let settings = &mut self.settings;
        let delta = delta as i64;
        match field {
            MicField::Channel => {
                if session.state.move_channel(delta as i32) {
                    self.save_inputs();
                }
                return;
            }
            MicField::Gate => {
                settings.mic_gate_db = (settings.mic_gate_db + delta * MIC_GATE_STEP_DB)
                    .clamp(MIC_GATE_MIN_DB, MIC_GATE_MAX_DB);
                for detector in &mut session.detectors {
                    detector.silence_threshold =
                        rsing_pitch::db_to_rms(settings.mic_gate_db as f64);
                }
            }
            MicField::Delay => {
                // Without a microphone there is nothing that could be late.
                let input = session.input();
                if delta == 0 || input.0.is_empty() {
                    return;
                }
                let old = phones::delay_of(settings, Some(&input));
                phones::set_delay(settings, &input, old + delta * MIC_DELAY_STEP_MS);
            }
            MicField::PictureOffset => {
                settings.picture_offset_ms = (settings.picture_offset_ms
                    + delta * PICTURE_OFFSET_STEP_MS)
                    .clamp(PICTURE_OFFSET_MIN_MS, PICTURE_OFFSET_MAX_MS);
            }
        }
        if delta != 0 {
            session.finding = None;
            self.save_settings();
        }
    }

    /// Start the measurement of the microphone delay, or stop the running one.
    pub(super) fn measure_mic_delay(&mut self) {
        let Some(session) = &mut self.pitch_test else {
            return;
        };
        session.state.field = MicField::Delay;
        // Nobody could be quiet for it during a party.
        let party = self.contest.game.is_some() || self.open_mic.page.running;
        if session.delay_test.is_some() {
            session.stop_delay_test();
        } else if session.can_measure() && !party {
            session.start_delay_test();
        }
    }

    /// Stop the capture of the mic test, wherever the game goes next.
    pub(super) fn close_pitch_test(&mut self) {
        self.pitch_test = None;
    }

    /// Leave the mic test.
    pub(super) fn stop_pitch_test(&mut self) {
        self.close_pitch_test();
        if let Some(origin) = self.intermission.mic_origin.take() {
            self.game.state = origin;
            self.contest_devices();
            return;
        }
        self.game.state = AppState::Settings;
        self.wake_song_mics();
    }

    /// Follow the microphones on every screen that listens without a song.
    pub(super) fn update_microphones(&mut self, dt_ms: f64) {
        self.contest.mic_signals.clear();
        self.contest.mic_labels.clear();
        let singers = self.singers();
        let inputs = self.inputs_for(&singers);
        if let Some(session) = &mut self.pitch_test {
            let confirming = session.state.transfer().is_some();
            session.state.follow(&inputs, &self.settings.channel_map);
            let measurement = session.update(dt_ms, &self.settings);
            if confirming && session.state.transfer().is_none() {
                self.dialog_focus = Default::default();
                self.pointer.cancel();
                self.hit_screen = None;
            }
            if let Some((input, delay_ms)) = measurement {
                phones::set_delay(&mut self.settings, &input, delay_ms);
                self.save_settings();
            }
            return;
        }
        let round = self.in_contest()
            && (self.game.state == AppState::ChallengeRound
                || (self.game.state == AppState::Party
                    && self.contest.page == rsing_ui::party_screen::Page::Round));
        let players = match self.game.state {
            AppState::PlayerSelect => self.player_select.num_players,
            AppState::Countdown if !self.game.session.karaoke => {
                self.game.session.num_players.max(1)
            }
            _ if round && singers.iter().any(|name| !name.is_empty()) => singers.len(),
            _ => match self.checked_players() {
                Some(players) => players,
                None => {
                    self.setup_mic = None;
                    return;
                }
            },
        };
        let setup = self.setup_mic.get_or_insert_with(SetupMic::new);
        if !round {
            for i in 0..setup.round_singers.len() {
                setup.clear_voice(i);
            }
            setup.round_singers.clear();
        }
        setup.update(players, &inputs, &self.settings);
        if round {
            let room = self.phone_desk.room();
            let seats = round_inputs(&singers, &inputs, mic::input_devices().as_deref(), |name| {
                room.map_or(rsing_phone::stage::Voice::NoPhone, |room| room.voice(name))
            });
            setup.round(
                singers,
                seats,
                &self.settings,
                &mut self.contest.mic_labels,
                &mut self.contest.mic_signals,
            );
        } else if self.game.state == AppState::OpenMic {
            setup.trace(&self.settings);
        }
        self.player_inputs.note(setup.inputs.clone());
    }

    /// The song that is being sung takes over the delays of its microphones,
    /// whenever one of them or one of the microphones is another one. Then the
    /// song also ends later or earlier, because the last notes arrive that much
    /// later or earlier. What is decided stays decided: singing goes on at the
    /// same place of the song.
    pub(super) fn follow_song_mics(&mut self) {
        let Screen::Gameplay(session) = &mut self.screen else {
            return;
        };
        if session.num_players == 0 {
            return;
        }
        let inputs = session.mic.inputs();
        self.player_inputs.note(inputs.clone());
        let delays = self.player_inputs.delays_ms(&self.settings);
        let engine = &mut session.engine;
        let slowest_ms = engine.mic_delay_ms();
        let remote = session.mic.remote();
        engine.set_stamped(&remote);
        for p in 0..session.num_players {
            if inputs.get(p) != session.playback.echo_inputs.get(p) {
                engine.reset_input(p);
            }
            if remote.get(p) == Some(&true) {
                let name = inputs.get(p).and_then(Option::as_ref);
                let measured = self
                    .phone_desk
                    .room()
                    .and_then(|room| room.automatic_delay(&name?.0));
                engine.automatic_delay(p, measured);
            }
        }
        session.playback.echo_inputs = inputs;
        let changed = (0..session.num_players).any(|p| engine.saved_delay_of(p) != delays[p]);
        if changed {
            engine.set_mic_delays(&delays);
        }
        if engine.take_delay_changed() || changed {
            session.playback.delay_changed = true;
        } else if engine.mic_delay_ms() == slowest_ms {
            return;
        }
        // The end of a Medley excerpt leaves room for every delay.
        if !self.medley.enabled {
            session.set_end(&self.game.session.parts(), &self.settings.singing);
        }
    }

    /// The delay of the slowest microphone in this round.
    pub(super) fn slowest_mic_ms(&self) -> f64 {
        if self.game.session.karaoke {
            return 0.0;
        }
        let players = self.game.session.num_players;
        self.player_inputs.slowest_ms(&self.settings, players)
    }

    /// The capture for a new song, with the inputs that the microphone page
    /// shows for these players. Normally it is running since the countdown.
    pub(super) fn take_mic(&mut self, players: usize) -> MicCapture {
        let inputs = self.song_inputs();
        let setup = self.setup_mic.take();
        let mut mic = setup.unwrap_or_else(SetupMic::new).mic;
        listen(&mut mic, players, &inputs);
        mic.set_gain_db(self.settings.singing.mic_gain_db as f64);
        // What was heard before the song does not belong to it.
        let _ = (mic.read_available(), mic.read_remote());
        mic
    }
}

/// Mic test screen: player chips with level meters, the device panel with
/// per-channel squares, the settings, and above them the absolute + relative
/// pitch cards. Their place also holds the help for a muted microphone, the
/// measurement of the delay and the test of the picture offset.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_pitch_test(
    st: &rsing_ui::PitchTestState,
    settings: &rsing_library::Settings,
    flash: Option<f32>,
    delay: Option<&Card>,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = rsing_ui::viewport_scale(w, h);
    // Header.
    let title = tr("Mic setup & pitch test");
    let tfont = FontSpec::body(ui_height(w, h, 0.03));
    let (tw, th) = text.measure(title, tfont, None);
    text_draw(
        gpu,
        text,
        list,
        (w - tw) / 2.0,
        h * 0.05 - th / 2.0,
        title,
        tfont,
        rsing_render::TEXT_DIM,
        None,
    );
    let hint = &pad::hint("1-6 = player   Up/Down = device   Left/Right = channel   Delete = hide or show   Esc = back");
    let hfont = FontSpec::body(ui_height(w, h, 0.022));
    let (hw, hh) = text.measure(hint, hfont, None);
    text_draw(
        gpu,
        text,
        list,
        (w - hw) / 2.0,
        h * 0.08 - hh / 2.0,
        hint,
        hfont,
        rsing_render::TEXT_DIM,
        None,
    );

    // Player chips.
    let total = w * 0.405;
    let chip_h = h * 0.04;
    let gap = w * 0.012;
    let chip_w = (total - gap * (MAX_PLAYERS - 1) as f32) / MAX_PLAYERS as f32;
    let mut cx = (w - total) / 2.0;
    let cy = h * 0.105;
    for i in 0..MAX_PLAYERS {
        let color = PLAYER_COLORS[i % PLAYER_COLORS.len()];
        let active = i == st.current;
        let chip = Rect::new(cx, cy, chip_w, chip_h);
        hits.push(HitRegion::new(chip, Action::MicPlayer(i)).rounded(14.0));
        let label = format!("P{}", i + 1);
        let lfont = FontSpec::body(ui_height(w, h, 0.04 * 0.42));
        if active {
            list.rrect(cx, cy, chip_w, chip_h, 14.0, color);
        } else {
            list.rrect(cx, cy, chip_w, chip_h, 14.0, rsing_render::PANEL_SOFT);
            list.rrect_stroke(
                cx,
                cy,
                chip_w,
                chip_h,
                14.0,
                1.0,
                rsing_render::PANEL_BORDER,
            );
        }
        let (_, lh) = text.measure(&label, lfont, None);
        let (lw, _) = text.measure(&label, lfont, None);
        text_draw(
            gpu,
            text,
            list,
            cx + chip_w / 2.0 - lw / 2.0,
            cy + chip_h / 2.0 - lh / 2.0,
            &label,
            lfont,
            if active { BG } else { rsing_render::TEXT_DIM },
            None,
        );
        if st.mics[i] != MicState::Works {
            let size = 15.0 * s;
            rsing_render::draw_icon(
                list,
                "mic",
                Rect::new(
                    cx + (chip_w - size) / 2.0,
                    cy + chip_h + 6.0 * s,
                    size,
                    size,
                ),
                DANGER,
            );
        }
        // Who holds which microphone shows at once when somebody sings.
        let level = (st.levels[i] - MIC_METER_MIN_DB) / -MIC_METER_MIN_DB;
        let meter_w = chip_w * level.clamp(0.0, 1.0) as f32;
        if meter_w > 1.0 {
            let loud = st.levels[i] >= settings.mic_gate_db as f64;
            let fill = if loud {
                color
            } else {
                rsing_render::TEXT_MUTED
            };
            list.rrect(cx, cy + chip_h + 5.0 * s, meter_w, 4.0 * s, 2.0 * s, fill);
        }
        cx += chip_w + gap;
    }

    // --- device panel (left) ---
    let panel = (w * 0.04, h * 0.20, w * 0.34, h * 0.72);
    list.rrect(
        panel.0,
        panel.1,
        panel.2,
        panel.3,
        20.0,
        rsing_render::PANEL,
    );
    list.rrect_stroke(
        panel.0,
        panel.1,
        panel.2,
        panel.3,
        20.0,
        1.0,
        rsing_render::PANEL_BORDER,
    );
    let dev_title = tr("INPUT DEVICES");
    let dfont = FontSpec::body(ui_height(w, h, 0.022));
    let (dw2, dh2) = text.measure(dev_title, dfont, None);
    text_draw(
        gpu,
        text,
        list,
        panel.0 + panel.2 / 2.0 - dw2 / 2.0,
        panel.1 + h * 0.03 - dh2 / 2.0,
        dev_title,
        dfont,
        rsing_render::TEXT_DIM,
        None,
    );

    let button = Rect::new(
        panel.0 + 20.0 * s,
        panel.1 + panel.3 - h * 0.105,
        panel.2 - 40.0 * s,
        h * 0.05,
    );
    phones::draw_button(gpu, text, list, button, s, hits);
    let all = st.devices.len() + st.hidden.len();
    if all == 0 {
        let msg = tr("none found");
        let empty_font = FontSpec::body(ui_height(w, h, 0.03));
        let (mw, mh) = text.measure(msg, empty_font, None);
        text_draw(
            gpu,
            text,
            list,
            panel.0 + panel.2 / 2.0 - mw / 2.0,
            panel.1 + panel.3 / 2.0 - mh / 2.0,
            msg,
            empty_font,
            rsing_render::TEXT_DIM,
            None,
        );
    } else {
        let (dev_name, ch) = st.assignment_for(st.current);
        let color = PLAYER_COLORS[st.current % PLAYER_COLORS.len()];
        let top = panel.1 + h * 0.075;
        let space = panel.1 + panel.3 - h * 0.11 - top;
        let focus = st.focused_row();
        let rows = device_rows(all, focus);
        let row_h = (h * 0.052).min(space / rows.len() as f32);
        for (i, d) in st.devices.iter().chain(&st.hidden).enumerate() {
            if !rows.contains(&i) {
                continue;
            }
            let row_y = top + (i - rows.start) as f32 * row_h;
            let hidden = i >= st.devices.len();
            let selected = d.name == dev_name && !hidden;
            hits.push(HitRegion::new(
                Rect::new(panel.0 + 8.0, row_y, panel.2 - 16.0, row_h - 4.0),
                Action::MicDevice(i),
            ));
            if focus == Some(i) {
                rsing_ui::motion::mark_focus(
                    Action::MicDevice(i),
                    Rect::new(panel.0 + 8., row_y, panel.2 - 16., row_h - 4.),
                    12.0,
                );
                list.rrect(
                    panel.0 + 8.0,
                    row_y,
                    panel.2 - 16.0,
                    row_h - 4.0,
                    12.0,
                    rsing_render::PANEL_SOFT,
                );
                list.rrect_stroke(
                    panel.0 + 8.0,
                    row_y,
                    panel.2 - 16.0,
                    row_h - 4.0,
                    12.0,
                    1.0,
                    if hidden {
                        rsing_render::TEXT_MUTED
                    } else {
                        color
                    },
                );
            }
            // The eye at the end, and before it the squares of the channels.
            let sq = row_h * 0.5;
            let eye = Rect::new(
                panel.0 + panel.2 - 14.0 - sq * 1.25,
                row_y + (row_h - 4.0 - sq) / 2.0,
                sq,
                sq,
            );
            if !d.remote {
                let spot = Rect::new(eye.x - sq * 0.2, row_y, sq * 1.6, row_h - 4.0);
                hits.push(HitRegion::new(spot, Action::MicHide(i)));
                let icon = if hidden { "eye_off" } else { "eye" };
                rsing_render::draw_icon(list, icon, eye, rsing_render::TEXT_MUTED);
            }
            let channels = if hidden { 0 } else { d.max_input_channels };
            let squares = channels as f32 * sq * 1.5;
            let mut sx = eye.x - sq * 0.35 - squares;
            for c in 0..channels {
                hits.push(HitRegion::new(
                    Rect::new(sx, row_y + (row_h - 4.0 - sq) / 2.0, sq, sq),
                    Action::MicChannel(i, c),
                ));
                if selected && c as i64 == ch {
                    list.rrect(
                        sx,
                        row_y + (row_h - 4.0 - sq) / 2.0,
                        sq,
                        sq,
                        sq / 3.0,
                        color,
                    );
                } else {
                    list.rrect_stroke(
                        sx,
                        row_y + (row_h - 4.0 - sq) / 2.0,
                        sq,
                        sq,
                        sq / 3.0,
                        1.0,
                        rsing_render::PANEL_BORDER,
                    );
                }
                sx += sq * 1.5;
            }
            let name_font = FontSpec::body(ui_height(w, h, 0.02));
            let avail = sx - squares - panel.0 - 28.0;
            // A registered phone stays here until somebody removes it.
            let missing = mic::remote_input(&d.name)
                .map(|phone| phone.state())
                .filter(|state| state.phone_missing());
            let mut name = d.name.clone();
            if let Some(notice) = missing.and_then(mic_notice) {
                name = format!("{name} · {}", tr(notice));
                let cross = eye;
                hits.push(HitRegion::new(cross, Action::MicForget(i)));
                let (edge, side) = (sq * 0.2, sq * 0.6);
                let inner = Rect::new(cross.x + edge, cross.y + edge, side, side);
                rsing_render::draw_icon(list, "cross", inner, rsing_render::TEXT_MUTED);
            }
            if hidden {
                name = format!("{name} · {}", tr("hidden"));
            }
            text_draw(
                gpu,
                text,
                list,
                panel.0 + 20.0,
                row_y + (row_h - 4.0) / 2.0 - h * 0.011,
                &name,
                name_font,
                match (missing.is_some() || hidden, selected) {
                    (true, true) => DANGER,
                    // Quiet, but whoever looks for a hidden one has to read it.
                    (true, false) if focus == Some(i) => rsing_render::TEXT,
                    (true, false) => rsing_ui::inks::ink(rsing_render::TEXT_MUTED, 3.0),
                    (false, true) => rsing_render::TEXT,
                    (false, false) => rsing_render::TEXT_DIM,
                },
                Some(avail),
            );
        }
        // Summary line.
        let summary = input_label(&dev_name, ch);
        let sfont = FontSpec::body(ui_height(w, h, 0.024));
        let (sw, sh) = text.measure(&summary, sfont, None);
        text_draw(
            gpu,
            text,
            list,
            panel.0 + panel.2 / 2.0 - sw / 2.0,
            panel.1 + panel.3 - h * 0.025 - sh / 2.0,
            &summary,
            sfont,
            color,
            None,
        );
    }

    let page = Page::new(w, h);
    draw_mic_settings(st, settings, gpu, text, list, page.settings, s, hits);
    if let Some(flash) = flash {
        draw_offset_test(flash, gpu, text, list, page.top, s);
    } else if let Some(delay) = delay {
        draw_card(list, page.top, s);
        delay_test::draw(delay, gpu, text, list, page.top, s, hits);
    } else if st.assignment_for(st.current).0.is_empty() {
        draw_card(list, page.top, s);
        card_line(
            gpu,
            text,
            list,
            page.top,
            page.top.centery() - 15.0 * s,
            tr("No microphone"),
            FontSpec::body(24.0 * s),
            rsing_render::TEXT,
        );
    } else if st.mics[st.current] == MicState::Muted {
        draw_muted(gpu, text, list, page.top, s);
    } else {
        draw_pitch(st, gpu, text, list, page.pitch, s);
        draw_tuning(st, gpu, text, list, page.tuning, s);
    }
}

fn input_label(device: &str, ch: i64) -> String {
    if device.is_empty() {
        return tr("No microphone").into();
    }
    message(
        "{device} · channel {channel}",
        &[
            ("device", device.to_owned()),
            ("channel", channel_label(ch)),
        ],
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_transfer(
    request: &mic_test::MicTransfer,
    focus: rsing_ui::ConfirmChoice,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    use rsing_ui::ConfirmChoice::{Abort, Resume};
    let player = |i: usize| ("player", format!("P{}", i + 1));
    let title = message(
        "Assign this channel to {player}?",
        &[player(request.player)],
    );
    let mut body = input_label(&request.input.0, request.input.1);
    for &owner in &request.owners {
        body.push('\n');
        body.push_str(&message(
            "{player} will be left without a microphone.",
            &[player(owner)],
        ));
    }
    hits.clear();
    draw_confirm_overlay(&title, &body, gpu, text, list, w, h);
    let buttons = [
        (tr("Cancel"), Command::Back, Resume),
        (tr("Take over"), Command::Confirm, Abort),
    ];
    let rects = confirmation_layout(text, &body, w, h)
        .buttons(buttons.len(), rsing_ui::viewport_scale(w, h));
    mouse::draw_buttons(rects, &buttons, Some(focus), gpu, text, list, w, h, hits);
}

/// The rows of the list that are shown. After many parties, only the ones around the
/// chosen input fit.
fn device_rows(devices: usize, own: Option<usize>) -> std::ops::Range<usize> {
    const MOST: usize = 14;
    let shown = devices.min(MOST);
    let first = own.unwrap_or(0).saturating_sub(shown / 2);
    let first = first.min(devices - shown);
    first..first + shown
}

/// The first two inputs are a stereo pair; players count the others from 1.
fn channel_label(channel: i64) -> String {
    match channel {
        0 => "L".into(),
        1 => "R".into(),
        other => (other + 1).to_string(),
    }
}

/// The cards on the right side of the page.
pub(super) struct Page {
    /// What the microphone of the selected player hears.
    pub(super) top: Rect,
    /// The two halves of `top`.
    pitch: Rect,
    tuning: Rect,
    settings: Rect,
}

impl Page {
    pub(super) fn new(w: f32, h: f32) -> Self {
        let gap = h * 0.015;
        let top = Rect::new(w * 0.40, h * 0.20, w * 0.56, h * 0.205);
        let half = (top.w - gap) / 2.0;
        let y = top.bottom() + gap;
        Page {
            pitch: Rect::new(top.x, top.y, half, top.h),
            tuning: Rect::new(top.right() - half, top.y, half, top.h),
            settings: Rect::new(top.x, y, top.w, h * 0.92 - y),
            top,
        }
    }
}

fn draw_card(list: &mut DrawList, card: Rect, s: f32) {
    use rsing_render::{PANEL, PANEL_BORDER};
    list.rrect(card.x, card.y, card.w, card.h, 22.0 * s, PANEL);
    list.rrect_stroke(card.x, card.y, card.w, card.h, 22.0 * s, s, PANEL_BORDER);
}

/// One line in the middle of a card whose center stands at `y`.
#[allow(clippy::too_many_arguments)]
fn card_line(
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    card: Rect,
    y: f32,
    content: &str,
    font: FontSpec,
    color: Color,
) {
    let line = Rect::new(card.x, y - font.size, card.w, 2.0 * font.size);
    rsing_ui::starlight::button_content(text, gpu, list, content, line, font, color, None);
}

/// The note that the selected player sings.
fn draw_pitch(
    st: &rsing_ui::PitchTestState,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    card: Rect,
    s: f32,
) {
    use rsing_render::{GOLD, TEXT, TEXT_DIM, TEXT_MUTED};
    use rsing_ui::inks::ink;
    draw_card(list, card, s);
    let title = numbered("PLAYER {n} — ABSOLUTE", st.current + 1);
    let mut line = |y: f32, content: &str, font: FontSpec, color: Color| {
        card_line(gpu, text, list, card, y, content, font, color);
    };
    line(
        card.y + 24.0 * s,
        &title,
        FontSpec::body(16.0 * s),
        TEXT_DIM,
    );
    let (middle, bottom) = (card.centery(), card.bottom() - 24.0 * s);
    let (big, small) = (FontSpec::heading(58.0 * s), FontSpec::body(20.0 * s));
    let (shown, stale) = st.shown_pitch(st.current);
    if let Some(pitch) = shown {
        let shade = |color| if stale { TEXT_MUTED } else { color };
        let info = message(
            "{pitch} semitones   {hz} Hz",
            &[
                ("pitch", format!("{pitch:+.2}")),
                ("hz", format!("{:.1}", rsing_pitch::pitch_to_hz(pitch))),
            ],
        );
        line(middle, &rsing_pitch::pitch_to_note(pitch), big, shade(TEXT));
        line(bottom, &info, small, shade(ink(GOLD, 4.5)));
    } else {
        let (notice, color) = match mic_notice(st.mics[st.current]) {
            Some(notice) => (notice, DANGER),
            None => ("no pitch detected", TEXT_DIM),
        };
        line(middle, "--", big, TEXT_MUTED);
        line(bottom, tr(notice), small, color);
    }
}

/// The size of the value in cents. Some languages end with the number, so it
/// must never be cut off; and it is the same for every value, or it would jump.
fn cents_font(text: &mut TextRenderer, card: Rect, s: f32) -> FontSpec {
    let widest = message("{cents} cents", &[("cents", "+50".into())]);
    let font = FontSpec::heading(38.0 * s);
    rsing_ui::starlight::fit(text, &widest, font, card.w - 56.0 * s, 0.5).1
}

/// How far the sung note is from the exact one.
fn draw_tuning(
    st: &rsing_ui::PitchTestState,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    card: Rect,
    s: f32,
) {
    use rsing_render::{GOLD, SURFACE_SOFT, TEXT, TEXT_DIM, TEXT_MUTED};
    use rsing_ui::inks::{good, ink};
    draw_card(list, card, s);
    let value_font = cents_font(text, card, s);
    let mut line = |list: &mut DrawList, y: f32, content: &str, font: FontSpec, color: Color| {
        card_line(gpu, text, list, card, y, content, font, color);
    };
    let title = FontSpec::body(16.0 * s);
    line(
        list,
        card.y + 24.0 * s,
        tr("RELATIVE (tuning)"),
        title,
        TEXT_DIM,
    );
    let (shown, stale) = st.shown_pitch(st.current);
    let Some(pitch) = shown else {
        let font = FontSpec::body(20.0 * s);
        let hint = tr("— sing to see tuning —");
        line(list, card.centery() + 4.0 * s, hint, font, TEXT_DIM);
        return;
    };
    let cents = rsing_pitch::pitch_to_cents(pitch);
    let color = match (stale, rsing_ui::cents_bucket(cents)) {
        (true, _) => TEXT_MUTED,
        (_, 0) => good(),
        (_, 1) => ink(GOLD, 3.0),
        (_, _) => DANGER,
    };
    let label = message("{cents} cents", &[("cents", format!("{cents:+.0}"))]);
    line(list, card.centery(), &label, value_font, color);
    // Tuning gauge: track, ±10c zone, needle.
    let width = card.w * 0.76;
    let (middle, height) = (card.centerx(), 14.0 * s);
    let y = card.bottom() - 34.0 * s;
    let round = height / 2.0;
    list.rrect(middle - width / 2.0, y, width, height, round, SURFACE_SOFT);
    let zone = width * 0.2;
    let good = good().lerp(BG, 0.65);
    list.rrect(middle - zone / 2.0, y, zone, height, round, good);
    list.line(middle, y, middle, y + height, 2.0 * s, TEXT);
    let half = 50.0f64;
    let x = middle + (cents.clamp(-half, half) / half) as f32 * (width / 2.0);
    let over = 4.0 * s;
    list.line(x, y - over, x, y + height + over, 3.0 * s, color);
}

/// What to do about a microphone that sends nothing but silence.
fn draw_muted(gpu: &Gpu, text: &mut TextRenderer, list: &mut DrawList, card: Rect, s: f32) {
    use rsing_ui::starlight;
    draw_card(list, card, s);
    let d = 84.0 * s;
    let (x, y) = (card.x + 28.0 * s, card.centery() - d / 2.0);
    list.circle(x, y, d, BG.lerp(DANGER, 0.14));
    list.circle_stroke(x, y, d, 2.0 * s, DANGER);
    let icon = Rect::new(x + d * 0.24, y + d * 0.24, d * 0.52, d * 0.52);
    rsing_render::draw_icon(list, "mic", icon, DANGER);
    let left = x + d + 26.0 * s;
    let width = card.right() - 24.0 * s - left;
    let notice = mic_notice(MicState::Muted).unwrap_or_default();
    let title = FontSpec::body(24.0 * s);
    let top = card.y + 20.0 * s;
    starlight::label(text, gpu, list, tr(notice), left, top, title, DANGER, width);
    let help = muted_help(card, s);
    let font = FontSpec::body(HELP_SIZE * s);
    let color = rsing_render::TEXT;
    starlight::paragraph(text, gpu, list, tr(MUTED_HELP), help, font, color);
}

/// Where the help of [`draw_muted`] stands.
fn muted_help(card: Rect, s: f32) -> Rect {
    let (left, top) = (card.x + 138.0 * s, card.y + 56.0 * s);
    Rect::new(
        left,
        top,
        card.right() - 24.0 * s - left,
        card.bottom() - 12.0 * s - top,
    )
}

/// The disc that lights up together with a click once per second. Eye and ear
/// find the picture offset without any numbers.
fn draw_offset_test(
    flash: f32,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    card: Rect,
    s: f32,
) {
    use rsing_render::{ACCENT, SURFACE_SOFT, TEXT_DIM};
    draw_card(list, card, s);
    let font = FontSpec::body(16.0 * s);
    let title = tr("Picture offset");
    card_line(
        gpu,
        text,
        list,
        card,
        card.y + 24.0 * s,
        title,
        font,
        TEXT_DIM,
    );
    let size = 88.0 * s;
    let x = card.centerx() - size / 2.0;
    let y = card.bottom() - 18.0 * s - size;
    list.circle_glow(x, y, size, ACCENT, 0.9 * flash);
    list.circle(x, y, size, SURFACE_SOFT);
    list.circle(x, y, size, ACCENT.with_alpha(flash));
    list.circle_stroke(x, y, size, 2.0 * s, ACCENT);
}

fn offset_label(settings: &rsing_library::Settings) -> String {
    match settings.picture_offset_ms {
        0 => "0 ms".to_string(),
        offset => format!("{offset:+} ms").replace('-', "−"),
    }
}

/// The settings that Tab reaches, and what each of them is good for. Nobody
/// has to select one to learn that.
const SETTINGS: [(MicField, &str, &str); 3] = [
    (
        MicField::Gate,
        "Noise gate",
        "Sounds below the mark count as silence. Raise it if music from the loudspeakers scores points, lower it if quiet singing is not recognized.",
    ),
    (
        MicField::Delay,
        "Mic delay",
        "Every voice reaches the game a little late, over Bluetooth even more. Raise this if your voice appears too late on the notes, lower it if it appears too early.",
    ),
    (
        MicField::PictureOffset,
        "Picture offset",
        "Many TVs show the picture later than they play the sound. This shifts notes, lyrics and video so that both match again. Select it for a test with a circle and a click: raise it if the circle flashes too late, lower it if it flashes too early.",
    ),
];

/// Text size of the explanations at 720p.
const HELP_SIZE: f32 = 16.0;

/// The rows of the settings card: label and value, with the explanation below.
struct SettingRow {
    all: Rect,
    /// Height of the line with label and value.
    head: f32,
    help: Rect,
}

fn setting_rows(card: Rect, s: f32) -> [SettingRow; 3] {
    // The picture offset needs the longest explanation.
    const SHARES: [f32; 3] = [0.31, 0.31, 0.38];
    let (pad, gap, footer) = (12.0 * s, 4.0 * s, 24.0 * s);
    let room = card.h - 2.0 * pad - footer - 2.0 * gap;
    let mut y = card.y + pad;
    SHARES.map(|share| {
        let all = Rect::new(card.x + pad, y, card.w - 2.0 * pad, room * share);
        y = all.bottom() + gap;
        let (side, head) = (14.0 * s, 36.0 * s);
        let help = Rect::new(
            all.x + side,
            all.y + head,
            all.w - 2.0 * side,
            all.h - head - 4.0 * s,
        );
        SettingRow { all, head, help }
    })
}

/// Noise gate with the live level, microphone delay and picture offset.
#[allow(clippy::too_many_arguments)]
fn draw_mic_settings(
    st: &rsing_ui::PitchTestState,
    settings: &rsing_library::Settings,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    card: Rect,
    s: f32,
    hits: &mut Vec<HitRegion>,
) {
    use rsing_render::{PANEL_SOFT, TEXT, TEXT_DIM, TEXT_MUTED};
    use rsing_ui::starlight;
    // Visible on the panels of light and dark themes.
    let groove = TEXT.with_alpha(0.12);
    let color = PLAYER_COLORS[st.current % PLAYER_COLORS.len()];
    draw_card(list, card, s);
    let label_w = card.w * 0.30;
    let value_w = 178.0 * s;
    let rows = setting_rows(card, s);
    for ((field, label, explanation), row) in SETTINGS.into_iter().zip(&rows) {
        let value = match field {
            MicField::Gate => format!("{} dB", settings.mic_gate_db).replace('-', "−"),
            MicField::Delay => {
                let input = st.assignment_for(st.current);
                format!("{} ms", phones::delay_of(settings, Some(&input)))
            }
            _ => offset_label(settings),
        };
        let (all, middle) = (row.all, row.all.y + row.head / 2.0);
        let selected = st.field == field;
        hits.push(HitRegion::new(all, Action::MicSetting(field, 0)).rounded(11.0 * s));
        if selected {
            list.rrect(all.x, all.y, all.w, all.h, 11.0 * s, PANEL_SOFT);
            list.rrect_stroke(all.x, all.y, all.w, all.h, 11.0 * s, s, color);
        }
        let font = FontSpec::body(18.0 * s);
        starlight::label(
            text,
            gpu,
            list,
            tr(label),
            row.help.x,
            middle - 12.0 * s,
            font,
            TEXT,
            label_w - 20.0 * s,
        );
        let help = FontSpec::body(HELP_SIZE * s);
        let shade = if selected { TEXT } else { TEXT_DIM };
        starlight::paragraph(text, gpu, list, tr(explanation), row.help, help, shade);
        let button = 28.0 * s;
        let y = middle - button / 2.0;
        let left = Rect::new(all.right() - value_w, y, button, button);
        let right = Rect::new(all.right() - button - 5.0 * s, y, button, button);
        starlight::centered(
            text,
            gpu,
            list,
            &value,
            (left.right() + right.x) / 2.0,
            middle - 12.0 * s,
            font,
            TEXT,
        );
        for (rect, icon, delta) in [(left, "arrow_left", -1), (right, "arrow_right", 1)] {
            list.rrect(rect.x, rect.y, rect.w, rect.h, 8.0 * s, groove);
            let inset = 7.0 * s;
            rsing_render::draw_icon(
                list,
                icon,
                Rect::new(
                    rect.x + inset,
                    rect.y + inset,
                    rect.w - 2.0 * inset,
                    rect.h - 2.0 * inset,
                ),
                TEXT,
            );
            hits.push(HitRegion::new(rect, Action::MicSetting(field, delta)).rounded(8.0 * s));
        }
        if field == MicField::Gate {
            let bar = Rect::new(
                all.x + label_w,
                middle - 5.0 * s,
                left.x - 18.0 * s - all.x - label_w,
                10.0 * s,
            );
            let share =
                |db: f64| ((db - MIC_METER_MIN_DB) / -MIC_METER_MIN_DB).clamp(0.0, 1.0) as f32;
            let level = st.levels[st.current];
            let gate = settings.mic_gate_db as f64;
            list.rrect(bar.x, bar.y, bar.w, bar.h, bar.h / 2.0, groove);
            let filled = bar.w * share(level);
            if filled > bar.h {
                let fill = if level >= gate { color } else { TEXT_MUTED };
                list.rrect(bar.x, bar.y, filled, bar.h, bar.h / 2.0, fill);
            }
            let x = bar.x + bar.w * share(gate);
            list.line(x, bar.y - 5.0 * s, x, bar.bottom() + 5.0 * s, 2.5 * s, TEXT);
        }
    }
    let help = rows[0].help;
    starlight::label(
        text,
        gpu,
        list,
        &pad::hint("Tab switches between the channel and these settings."),
        help.x,
        card.bottom() - 30.0 * s,
        FontSpec::body(14.0 * s),
        TEXT_DIM,
        help.w,
    );
}

/// Left end of the level meter; the right end is full scale.
const MIC_METER_MIN_DB: f64 = -70.0;

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_platform::mic::DeviceSpec;

    fn app() -> App {
        App::from_library(
            Vec::new(),
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-rsing-themes")),
        )
    }

    /// An app that saves into a temporary file.
    struct Saving(App, PathBuf);

    impl Saving {
        fn new(name: &str) -> Self {
            let file =
                std::env::temp_dir().join(format!("rsing-mics-{name}-{}.json", std::process::id()));
            let mut app = app();
            app.settings_file = Some(file.clone());
            Saving(app, file)
        }

        fn saved(&self) -> rsing_library::Settings {
            rsing_library::load_settings_reported(Some(&self.1)).0
        }
    }

    impl Drop for Saving {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.1);
        }
    }

    fn devices(names: &[&str]) -> Option<Arc<InputDevices>> {
        let list = names.iter().enumerate();
        Some(Arc::new(InputDevices {
            list: list
                .map(|(index, name)| DeviceSpec {
                    index,
                    name: name.to_string(),
                    max_input_channels: 2,
                    remote: false,
                })
                .collect(),
            default_index: Some(0),
            hidden: Vec::new(),
        }))
    }

    /// A detector remembers what it heard last. With one for all microphones, a voice would
    /// change what is heard of the others.
    #[test]
    fn nobody_changes_what_is_heard_of_the_others() {
        let settings = rsing_library::Settings::default();
        let mut noise = 1_u32;
        let mut sound = |hz: f64, block: usize, voice: f64, breath: f64| -> Vec<f32> {
            let sample = |i: usize| {
                let t = (block * BLOCK_SIZE + i) as f64 / f64::from(SAMPLE_RATE);
                noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let hiss = f64::from(noise >> 16) / 32768. - 1.;
                let turns = std::f64::consts::TAU * hz * t;
                let partials = (1..6).map(|h| (turns * f64::from(h)).sin() / f64::from(h));
                (voice * partials.sum::<f64>() + breath * hiss) as f32
            };
            (0..BLOCK_SIZE).map(sample).collect()
        };
        // Hardly to be heard behind the breath, so the memory decides now and then.
        let weak: Vec<_> = (0..60).map(|i| sound(196., i, 0.05, 0.1)).collect();
        let loud: Vec<_> = (0..60).map(|i| sound(523., i, 0.2, 0.)).collect();
        let heard = |neighbor: &dyn Fn(usize) -> Vec<f32>| -> Vec<_> {
            let mut mic = SetupMic::new();
            let mut listen = |i: usize| {
                mic.sound = vec![neighbor(i), weak[i].clone()];
                mic.trace(&settings);
                mic.traces[1].pitch(mic::clock_ms())
            };
            (0..60).map(&mut listen).collect()
        };
        let alone = heard(&|_| Vec::new());
        assert!(alone.iter().any(Option::is_some) && alone.iter().any(Option::is_none));
        assert_eq!(alone, heard(&|i| loud[i].clone()));
    }

    #[test]
    fn channels_after_the_stereo_pair_are_counted_from_one() {
        assert_eq!([0, 1, 2, 7].map(channel_label), ["L", "R", "3", "8"]);
    }

    #[test]
    fn a_microphone_is_hidden_and_shown_again_with_one_key() {
        let mut game = Saving::new("hidden");
        game.0.start_pitch_test();
        // What the search says as soon as the wish is known.
        let show = |game: &mut Saving, seen: &[&str], hidden: &[&str]| {
            let mut found = devices(seen).unwrap();
            let there = Arc::make_mut(&mut found);
            there.hidden = devices(hidden).unwrap().list.clone();
            let session = game.0.pitch_test.as_mut().unwrap();
            session.show_devices(Some(found));
        };
        show(&mut game, &["Remote Desktop", "USB"], &[]);
        game.0.key_down(KeyCode::Delete, None);
        assert!(game.saved().hidden_mics.contains("Remote Desktop"));
        show(&mut game, &["USB"], &["Remote Desktop"]);
        // Up/Down gets there, but the player does not sing into it.
        game.0.key_down(KeyCode::ArrowDown, None);
        assert!(game.0.settings.channel_map.is_empty());
        let session = game.0.pitch_test.as_ref().unwrap();
        assert_eq!(session.state.assignment_for(0).0, "USB");
        game.0.key_down(KeyCode::Delete, None);
        assert!(game.saved().hidden_mics.is_empty());
        // The eye in the row does the same.
        show(&mut game, &["Remote Desktop", "USB"], &[]);
        game.0.hide_or_show_mic(1);
        assert!(game.saved().hidden_mics.contains("USB"));
        game.0.hide_or_show_mic(7);
        assert_eq!(game.0.settings.hidden_mics.len(), 1);
    }

    #[test]
    fn taking_a_channel_is_modal_cancelable_and_persistent() {
        use crate::gamepad::tests::{press, KeysAgain};
        use rsing_platform::gamepad::Button;
        let _keys = KeysAgain;
        let mut game = Saving::new("take-channel");
        let left = ("Radio".to_string(), 0);
        let right = ("Radio".to_string(), 1);
        let old = mic::Assignments::from([(0, left.clone()), (1, right.clone())]);
        game.0
            .player_inputs
            .note(vec![Some(left.clone()), Some(right.clone())]);
        game.0.settings.channel_map = old.clone();
        game.0.start_pitch_test();
        game.0
            .pitch_test
            .as_mut()
            .unwrap()
            .show_devices(devices(&["Radio", "Laptop"]));
        let pick = Action::MicChannel(0, 1);
        game.0.mouse_action(pick);
        assert!(game.0.mic_transfer_open());
        assert_eq!(game.0.dialog_focus, rsing_ui::ConfirmChoice::Resume);
        game.0.mouse_action(Action::MicPlayer(4));
        game.0.key_down(KeyCode::Digit3, None);
        assert_eq!(game.0.pitch_test.as_ref().unwrap().state.current, 0);
        game.0.key_down(KeyCode::Enter, None);
        assert!(!game.0.mic_transfer_open());
        assert_eq!(game.0.settings.channel_map, old);
        assert!(!game.1.exists());
        game.0.mouse_action(pick);
        game.0.mouse_button(winit::event::MouseButton::Right, true);
        assert!(!game.0.mic_transfer_open());
        assert_eq!(game.0.game.state, AppState::PitchTest);
        assert_eq!(game.0.settings.channel_map, old);
        game.0.key_down(KeyCode::Digit1, None);
        press(&mut game.0, Button::Right);
        assert!(game.0.mic_transfer_open());
        press(&mut game.0, Button::East);
        assert_eq!(game.0.settings.channel_map, old);
        game.0.mouse_action(pick);
        press(&mut game.0, Button::Right);
        press(&mut game.0, Button::South);
        assert!(!game.0.mic_transfer_open());
        let saved = game.saved();
        assert!(game.0.player_inputs.of(1).is_none());
        assert_eq!(saved.channel_map[&0], right);
        assert_eq!(saved.channel_map[&1], mic_test::Assignment::default());
        let mut reopened = PitchTestSession::new(&saved, &saved.channel_map);
        reopened.show_devices(devices(&["Laptop", "Radio"]));
        assert_eq!(reopened.state.assignment_for(0), right);
        assert_eq!(
            reopened.state.assignment_for(1),
            mic_test::Assignment::default()
        );
        assert_eq!(input_label("", 0), tr("No microphone"));
    }

    #[test]
    fn every_change_on_the_microphone_page_is_saved_at_once() {
        // Cmd+Q ends the program without leaving the page first.
        let mut game = Saving::new("page");
        game.0.start_pitch_test();
        let session = game.0.pitch_test.as_mut().unwrap();
        session.show_devices(devices(&["Built-in", "USB"]));
        game.0.key_down(KeyCode::ArrowDown, None);
        assert!(game.0.mic_transfer_open());
        game.0.mouse_action(Action::Command(Command::Confirm));
        assert_eq!(game.saved().channel_map[&0], ("USB".to_string(), 0));
        game.0.key_down(KeyCode::ArrowRight, None);
        if game.0.mic_transfer_open() {
            game.0.key_down(KeyCode::ArrowRight, None);
            game.0.key_down(KeyCode::Enter, None);
        }
        assert_eq!(game.saved().channel_map[&0], ("USB".to_string(), 1));

        for _ in 0..3 {
            game.0.key_down(KeyCode::Tab, None);
            game.0.key_down(KeyCode::ArrowRight, None);
        }
        let saved = game.saved();
        let before = rsing_library::Settings::default();
        assert_eq!(saved.mic_gate_db, before.mic_gate_db + MIC_GATE_STEP_DB);
        let usb = ("USB".to_string(), 1);
        let delay = saved.mic_delay_of(Some(&usb));
        assert_eq!(delay, before.mic_delay_ms + MIC_DELAY_STEP_MS);
        assert_eq!(saved.mic_delays.len(), 1, "no other microphone changes");
        assert_eq!(saved.mic_delay_ms, before.mic_delay_ms);
        assert_eq!(saved.picture_offset_ms, PICTURE_OFFSET_STEP_MS);
        for _ in 0..50 {
            game.0.change_mic_setting(MicField::PictureOffset, 1);
        }
        assert_eq!(game.saved().picture_offset_ms, PICTURE_OFFSET_MAX_MS);
        // A click on the row only selects it.
        game.0.change_mic_setting(MicField::Delay, 0);
        assert_eq!(game.saved().mic_delays, saved.mic_delays);

        game.0.request_statistics_quit();
        assert!(game.0.quit_requested && game.0.pitch_test.is_none());
    }

    #[test]
    fn a_new_microphone_appears_while_the_page_is_open() {
        let mut app = app();
        app.start_pitch_test();
        let session = app.pitch_test.as_mut().unwrap();
        session.show_devices(None);
        assert!(session.state.devices.is_empty());
        session.show_devices(devices(&["Built-in"]));
        assert_eq!(session.state.assignment_for(2).0, "Built-in");
        session.show_devices(devices(&["Built-in", "USB"]));
        assert_eq!(session.state.devices.len(), 2);
        assert_eq!(session.state.assignment_for(1).0, "USB");
    }

    #[test]
    fn every_language_has_room_for_the_explanations() {
        use rsing_ui::i18n::set_language;
        use rsing_ui::starlight::paragraph_font;
        // Smaller than this would be hard to read next to the labels.
        const SMALLEST: f32 = 13.0;
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            set_language(language);
            for (w, h) in [
                (1280.0, 720.0),
                (2560.0, 1440.0),
                (640.0, 360.0),
                (1024.0, 768.0),
                (3440.0, 1440.0),
            ] {
                let s = rsing_ui::viewport_scale(w, h);
                let page = Page::new(w, h);
                assert!(page.top.bottom() < page.settings.y);
                assert!(page.pitch.right() < page.tuning.x);
                let rows = setting_rows(page.settings, s);
                assert!(rows[2].all.bottom() < page.settings.bottom() - 30.0 * s);
                let mut texts: Vec<_> = SETTINGS
                    .iter()
                    .zip(&rows)
                    .map(|((_, _, explanation), row)| (*explanation, row.help))
                    .collect();
                texts.push((MUTED_HELP, muted_help(page.top, s)));
                for (content, room) in texts {
                    let font = FontSpec::body(HELP_SIZE * s);
                    let room = (room.w, room.h);
                    let font = paragraph_font(&mut text, tr(content), font, room, 0.65);
                    let (width, height) = text.measure(tr(content), font, Some(room.0));
                    let place = format!("{language:?} {w}x{h}: {}", tr(content));
                    assert!(width <= room.0 + 0.01 && height <= room.1, "{place}");
                    assert!(font.size >= SMALLEST * s, "{} px, {place}", font.size / s);
                }
            }
        }
        set_language(rsing_library::Language::default());
    }

    #[test]
    fn the_chosen_input_is_always_among_the_shown_rows() {
        assert_eq!(device_rows(3, Some(2)), 0..3);
        assert_eq!(device_rows(0, None), 0..0);
        for own in 0..40 {
            let rows = device_rows(40, Some(own));
            assert!(rows.len() == 14 && rows.contains(&own) && rows.end <= 40);
        }
    }

    #[test]
    fn no_language_cuts_off_a_line_beside_the_voice() {
        use rsing_ui::i18n::set_language;
        use rsing_ui::starlight::fit;
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            set_language(language);
            for (w, h) in [(1280.0, 720.0), (1024.0, 768.0), (3440.0, 1440.0)] {
                let s = rsing_ui::viewport_scale(w, h);
                let Page { pitch, tuning, .. } = Page::new(w, h);
                let note = [("pitch", "+10.25".into()), ("hz", "1046.5".into())];
                let muted = mic_notice(MicState::Muted).unwrap();
                let failed = mic_notice(MicState::Failed).unwrap();
                let [off, away] = [MicState::Off, MicState::Away].map(|m| mic_notice(m).unwrap());
                let (small, title) = (FontSpec::body(20.0 * s), FontSpec::body(16.0 * s));
                let cents = cents_font(&mut text, tuning, s);
                for (content, font, card) in [
                    (numbered("PLAYER {n} — ABSOLUTE", 4), title, pitch),
                    (message("{pitch} semitones   {hz} Hz", &note), small, pitch),
                    (tr("no pitch detected").into(), small, pitch),
                    (tr(muted).into(), small, pitch),
                    (tr(failed).into(), small, pitch),
                    (tr(off).into(), small, pitch),
                    (tr(away).into(), small, pitch),
                    (tr("RELATIVE (tuning)").into(), title, tuning),
                    (tr("— sing to see tuning —").into(), small, tuning),
                    (
                        message("{cents} cents", &[("cents", "−48".into())]),
                        cents,
                        tuning,
                    ),
                ] {
                    // The room that `button_content` leaves for one line.
                    let shown = fit(&mut text, &content, font, card.w - font.size, 0.65);
                    assert_eq!(shown.0, content, "{language:?} {w}x{h}");
                }
            }
        }
        set_language(rsing_library::Language::default());
    }

    #[test]
    fn six_players_can_be_chosen_by_key_and_by_mouse() {
        let mut app = app();
        app.start_pitch_test();
        for (key, player) in [
            (KeyCode::Digit6, 5),
            (KeyCode::Digit5, 4),
            (KeyCode::Digit1, 0),
        ] {
            app.key_down(key, None);
            assert_eq!(app.pitch_test.as_ref().unwrap().state.current, player);
        }
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("skipped: no GPU");
            return;
        };
        let mut text = TextRenderer::new();
        for (w, h) in [
            (1280.0, 720.0),
            (640.0, 360.0),
            (1024.0, 768.0),
            (3440.0, 1440.0),
        ] {
            let mut hits = Vec::new();
            let list = &mut DrawList::new();
            let state = &app.pitch_test.as_ref().unwrap().state;
            draw_pitch_test(
                state,
                &app.settings,
                None,
                None,
                &gpu,
                &mut text,
                list,
                w,
                h,
                &mut hits,
            );
            let chips = hits.iter().filter_map(|hit| match hit.action {
                Action::MicPlayer(player) => Some((player, hit.rect)),
                _ => None,
            });
            let chips: Vec<_> = chips.collect();
            assert_eq!(chips.len(), MAX_PLAYERS);
            // Canti stands beside them.
            assert!(chips[0].1.x > w * 0.29 && chips[MAX_PLAYERS - 1].1.right() < w * 0.71);
            for (i, pair) in chips.windows(2).enumerate() {
                assert_eq!(pair[0].0, i);
                assert!(pair[0].1.right() < pair[1].1.x);
            }
        }
    }

    #[test]
    fn the_disc_belongs_to_the_picture_offset_only() {
        let mut app = app();
        app.start_pitch_test();
        app.change_mic_setting(MicField::PictureOffset, -1);
        assert_eq!(app.settings.picture_offset_ms, -PICTURE_OFFSET_STEP_MS);
        app.update_microphones(16.0);
        let session = app.pitch_test.as_mut().unwrap();
        let clicks = session.clicks.as_ref().unwrap();
        let clock = clicks.clock().clone();
        clock.set_position_ms(3500.0 + PICTURE_OFFSET_STEP_MS as f64);
        assert_eq!(session.flash(&app.settings), Some(1.0));
        clock.set_position_ms(3500.0);
        assert_eq!(session.flash(&app.settings), Some(0.0), "not yet");
        // The page returns to the pitch as soon as a microphone is chosen.
        session.show_pitch();
        assert_eq!(session.flash(&app.settings), None);
        app.update_microphones(16.0);
        assert!(app.pitch_test.as_ref().unwrap().clicks.is_none());
    }

    #[test]
    fn enter_measures_the_delay_and_every_change_ends_that() {
        let mut game = Saving::new("measure");
        let app = &mut game.0;
        app.start_pitch_test();
        app.key_down(KeyCode::Enter, None);
        let session = app.pitch_test.as_mut().unwrap();
        assert!(session.delay_test.is_none(), "without a microphone");
        assert!(session.delay_card().is_none());

        session.show_devices(devices(&["Built-in", "USB"]));
        let running = |app: &App| {
            let session = app.pitch_test.as_ref().unwrap();
            matches!(session.delay_card(), Some(Card::Running(_)))
        };
        for end in [KeyCode::Enter, KeyCode::Tab, KeyCode::ArrowDown] {
            app.key_down(KeyCode::Enter, None);
            app.update_microphones(16.0);
            assert!(running(app), "{end:?}");
            app.key_down(end, None);
            app.update_microphones(16.0);
            assert!(!running(app), "{end:?}");
            if end == KeyCode::ArrowDown {
                assert!(app.mic_transfer_open());
                assert!(!app.pitch_test.as_ref().unwrap().measures());
                app.key_down(KeyCode::Escape, None);
                assert!(!app.mic_transfer_open());
                assert!(app.settings.channel_map.is_empty());
            }
        }

        // The loudspeakers of a test do not play. That changes no setting.
        app.key_down(KeyCode::Enter, None);
        app.update_microphones(5000.0);
        let done = |app: &App| {
            let session = app.pitch_test.as_ref().unwrap();
            matches!(session.delay_card(), Some(Card::Done(_)))
        };
        assert!(done(app));
        assert!(app.settings.mic_delays.is_empty());
        // Nor beside the name of a player with another microphone.
        app.key_down(KeyCode::Digit2, None);
        app.update_microphones(16.0);
        assert!(!done(app));
        app.key_down(KeyCode::Digit1, None);
        app.key_down(KeyCode::Enter, None);
        app.update_microphones(5000.0);
        assert!(done(app));
        // A result does not stand beside a value that somebody has changed since.
        app.key_down(KeyCode::ArrowRight, None);
        assert!(!done(app));
    }

    #[test]
    fn a_delay_belongs_to_the_microphone_and_not_to_the_player() {
        let mut game = Saving::new("delays");
        let app = &mut game.0;
        app.start_pitch_test();
        // Without a microphone there is nothing to change.
        app.change_mic_setting(MicField::Delay, 1);
        assert!(app.settings.mic_delays.is_empty());
        let session = app.pitch_test.as_mut().unwrap();
        session.show_devices(devices(&["Radio", "Laptop"]));
        // Old settings could already have two players on the same input.
        let saved = mic::Assignments::from([
            (0, ("Radio".into(), 0)),
            (1, ("Radio".into(), 1)),
            (2, ("Radio".into(), 1)),
        ]);
        session.state.follow(&saved, &saved);
        let shown = |app: &App| {
            let state = &app.pitch_test.as_ref().unwrap().state;
            let delay = |p| app.settings.mic_delay_of(Some(&state.assignment_for(p)));
            [0, 1, 2, 3].map(delay)
        };
        app.key_down(KeyCode::Digit2, None);
        app.change_mic_setting(MicField::Delay, -5);
        // The extra saved owner is silent and has no channel delay.
        assert_eq!(
            app.pitch_test.as_ref().unwrap().state.assignment_for(2),
            mic_test::Assignment::default()
        );
        assert_eq!(shown(app)[..3], [200, 150, 200]);
        app.key_down(KeyCode::Digit1, None);
        app.change_mic_setting(MicField::Delay, 3);
        assert_eq!(shown(app)[..3], [230, 150, 200]);
        // Whoever takes over a microphone takes over its delay.
        let state = &mut app.pitch_test.as_mut().unwrap().state;
        state.select_input(0, Some(1));
        assert_eq!(state.resolve_transfer(true).unwrap().owners, [1, 2]);
        assert_eq!(shown(app)[0], 150);
    }

    #[test]
    fn a_microphone_that_was_pulled_out_keeps_its_place() {
        let input = |name: &str| Some((name.to_string(), 0));
        let mut inputs = PlayerInputs::default();
        let mut settings = rsing_library::Settings::default();
        settings.set_mic_delay(&input("Radio").unwrap(), 330);
        settings.set_mic_delay(&input("Laptop").unwrap(), 90);
        assert_eq!(inputs.delays_ms(&settings), [200.0; MAX_PLAYERS]);
        inputs.note(vec![input("Laptop"), input("Radio")]);
        inputs.note(vec![None, None]);
        assert_eq!(inputs.delays_ms(&settings)[..3], [90.0, 330.0, 200.0]);
        assert_eq!(inputs.slowest_ms(&settings, 1), 90.0);
        assert_eq!(inputs.slowest_ms(&settings, 2), 330.0);
    }

    #[test]
    fn the_test_track_clicks_where_the_disc_expects_it() {
        let track = click_track();
        assert_eq!(track.duration_ms(), CLICKS as f64 * OFFSET_TEST_MS);
        let rate = SAMPLE_RATE as usize;
        for click in 0..CLICKS {
            let second = &track.samples[click * rate * 2..(click + 1) * rate * 2];
            let first = second.iter().position(|s| s.abs() > 0.01).unwrap() / 2;
            let last = second.iter().rposition(|s| s.abs() > 0.001).unwrap() / 2;
            assert!(first.abs_diff(rate / 2) < 10, "{first}");
            assert!(last < rate * 52 / 100, "{last}");
        }
    }

    #[test]
    fn the_round_keeps_empty_seats_and_shares_its_capture_with_the_countdown() {
        use rsing_library::{stats::Person, ContestKind};
        use rsing_ui::{
            contest::{Game, Start},
            party_screen::Page,
        };
        for kind in ContestKind::ALL {
            let mut app = app();
            let teams = if kind.limits().teams.is_some() {
                vec![vec![0, 1], vec![2, 3]]
            } else {
                Vec::new()
            };
            app.contest.begin(
                Game::start(Start {
                    kind,
                    people: (0..4)
                        .map(|p| Person::guest(format!("Singer {p}")))
                        .collect(),
                    teams,
                    at_once: 2,
                    rounds: 2,
                    options: Default::default(),
                    medley_songs: 0,
                    seed: 1,
                })
                .unwrap(),
            );
            app.show_contest(Page::Round);
            let game = app.contest.game.as_mut().unwrap();
            let core = game.core_mut();
            let second = core.current().unwrap().seats[1].singer.unwrap();
            core.rounds[0].seats[0].singer = None;
            let names = app.singers();
            assert_eq!(
                names,
                [String::new(), format!("Singer {second}")],
                "{kind:?}"
            );
            app.update_microphones(16.);
            assert_eq!(app.contest.mic_signals.len(), 2);
            assert!(app.contest.mic_signals[0].sung.is_empty());
            assert!(app.contest.mic_labels[0].0.is_empty());
            app.open_contest_mics();
            assert!(app.setup_mic.is_none());
            assert_eq!(app.singers(), names);
            app.update_microphones(16.);
            assert!(app.contest.mic_signals.is_empty() && app.setup_mic.is_none());
            app.stop_pitch_test();
            app.update_microphones(16.);
            assert!(app.setup_mic.is_some() && app.pitch_test.is_none());
            app.show_contest(Page::Table);
            app.update_microphones(16.);
            assert!(app.contest.mic_signals.is_empty() && app.setup_mic.is_none());
            app.show_contest(Page::Round);
            app.update_microphones(16.);
            let capture = app.setup_mic.as_ref().unwrap().detectors.as_ptr();
            app.game.state = AppState::Countdown;
            app.update_microphones(16.);
            assert!(app.contest.mic_signals.is_empty());
            let setup = app.setup_mic.as_ref().unwrap();
            assert!(setup.round_singers.is_empty());
            assert_eq!(setup.detectors.as_ptr(), capture);
            let _mic = app.take_mic(2);
            assert!(app.setup_mic.is_none());
        }
    }

    #[test]
    fn the_round_draws_only_the_voice_of_the_current_singer_and_channel() {
        use rsing_phone::stage::Voice;
        let mut devices = devices(&["USB", "Mobile"]).unwrap();
        Arc::make_mut(&mut devices).list[1].remote = true;
        let usb = ("USB".to_owned(), 0);
        let phone = ("Mobile".to_owned(), 0);
        let mut setup = SetupMic::new();
        let settings = rsing_library::Settings::default();
        let sound: Vec<_> = (0..BLOCK_SIZE)
            .map(|i| {
                let phase = std::f64::consts::TAU * 220.0 * i as f64 / f64::from(SAMPLE_RATE);
                (0.25 * phase.sin()) as f32
            })
            .collect();
        let frame = |setup: &mut SetupMic,
                     names: [&str; 2],
                     source: [mic_test::Assignment; 2],
                     voice: Voice| {
            let names = names.map(str::to_string).to_vec();
            let map = mic::Assignments::from([(0, usb.clone()), (1, phone.clone())]);
            let channels = round_inputs(&names, &map, Some(&devices), |name| {
                if name == "Bob" {
                    voice.clone()
                } else {
                    Voice::NoPhone
                }
            });
            let pitch = |ago, pitch| mic::RemotePitch {
                recorded_ms: mic::clock_ms() - ago,
                pitch: Some(pitch),
                level_db: -10.,
            };
            let remote = vec![pitch(65., 2.), pitch(25., 7.)];
            setup.observe(
                source.map(Some).to_vec(),
                vec![sound.clone(), vec![]],
                vec![vec![], remote],
                &settings,
            );
            let (mut labels, mut signals) = (Vec::new(), Vec::new());
            setup.round(names, channels, &settings, &mut labels, &mut signals);
            (labels, signals)
        };
        let both = ["Ada", "Bob"];
        let assigned = [usb.clone(), phone.clone()];
        let (labels, _) = frame(&mut setup, both, assigned.clone(), Voice::On);
        assert_eq!(
            labels,
            [("USB · 1".into(), true), (tr("Phones").into(), true)]
        );
        let (_, heard) = frame(&mut setup, both, assigned.clone(), Voice::On);
        assert!(heard[0].level > 0. && !heard[0].sung.is_empty());
        assert_eq!(heard[0].note.as_deref(), Some("A3"));
        assert_eq!(heard[1].note.as_deref(), Some("G4"));
        assert_eq!(heard[1].level, 1.);
        assert_eq!(heard[1].sung[0].len(), 2);
        assert!(heard[1].sung[0][0].1 > heard[1].sung[0][1].1);
        let empty = |s: &MicSignal| s.level == 0. && s.sung.is_empty() && s.note.is_none();
        let (_, changed) = frame(&mut setup, ["Cid", "Bob"], assigned.clone(), Voice::On);
        assert!(empty(&changed[0]) && !empty(&changed[1]));
        let (_, absent) = frame(&mut setup, ["", "Bob"], assigned.clone(), Voice::Away);
        assert!(absent.iter().all(empty));
        let (_, pending) = frame(&mut setup, both, [phone.clone(), usb.clone()], Voice::On);
        assert!(pending.iter().all(empty));
        setup.states[..2].copy_from_slice(&[MicState::Failed, MicState::Off]);
        let (labels, failed) = frame(&mut setup, both, assigned, Voice::On);
        assert!(failed.iter().all(empty));
        assert!(labels.iter().all(|(_, ready)| !ready));
    }

    #[test]
    fn a_shared_channel_never_duplicates_the_curve_on_other_cards() {
        use rsing_phone::stage::Voice;
        let devices = devices(&["USB"]);
        let mut saved = mic::Assignments::new();
        for i in [0, 1] {
            saved.insert(i, ("USB".into(), 1));
        }
        let inputs = round_inputs(
            &["Ada".into(), "Ben".into()],
            &saved,
            devices.as_deref(),
            |_| Voice::NoPhone,
        );
        assert!(matches!(inputs[0], RoundInput::Ready { .. }));
        assert!(matches!(inputs[1], RoundInput::Missing("No microphone")));
        let mut single = devices.unwrap();
        Arc::make_mut(&mut single).list[0].max_input_channels = 1;
        let saved = mic::Assignments::from([(1, ("USB".into(), 0))]);
        let inputs = round_inputs(&["Ada".into(), "Ben".into()], &saved, Some(&single), |_| {
            Voice::NoPhone
        });
        assert!(matches!(inputs[0], RoundInput::Missing("No microphone")));
        assert!(matches!(inputs[1], RoundInput::Ready { .. }));
    }

    #[test]
    fn microphones_listen_in_the_setup_and_the_countdown_and_move_into_the_song() {
        let mut app = app();
        for state in [AppState::PlayerSelect, AppState::Countdown] {
            app.game.state = state;
            app.update_microphones(16.0);
            assert!(app.setup_mic.is_some(), "{state:?}");
        }
        let mic = app.take_mic(2);
        assert!(app.setup_mic.is_none());
        assert_eq!(mic.states(), [MicState::Works; MAX_PLAYERS]);
        for state in [AppState::MainMenu, AppState::SongSelect, AppState::Gameplay] {
            app.game.state = AppState::PlayerSelect;
            app.update_microphones(16.0);
            app.game.state = state;
            app.update_microphones(16.0);
            assert!(app.setup_mic.is_none(), "{state:?}");
        }
    }
}
