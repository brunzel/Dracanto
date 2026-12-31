//! Decisions that belong to an evening, between the songs.
use super::*;
use rsing_library::stats::Person;
use rsing_phone::stage::Voice;
use rsing_platform::mic;
use rsing_ui::{
    contest::{Exchange, Game, SingerLimit},
    mic_test::Assignment,
    navigation::Direction,
    party_screen::{step, turn, Page},
    people::{Origin, People, Target, View},
    ConfirmChoice, ProfileTarget,
};

#[derive(Default)]
pub(super) struct Intermission {
    pub page: People,
    /// Page under the microphone settings. Its focus and current round stay intact.
    pub mic_origin: Option<AppState>,
    pub heard: Vec<bool>,
    pub waived: Vec<bool>,
    waiting: Option<Box<GameplaySession>>,
}

/// What each seat expects. The microphone worker follows changes asynchronously,
/// so a channel can be displayed only after the actual source matches it.
pub(super) enum RoundInput {
    Waiting,
    Missing(&'static str),
    Ready { source: Assignment, phone: bool },
}

pub(super) fn round_inputs(
    singers: &[String],
    inputs: &mic::Assignments,
    devices: Option<&mic::InputDevices>,
    voice: impl Fn(&str) -> Voice,
) -> Vec<RoundInput> {
    let assigned = devices
        .map(|d| mic::assign_inputs(singers.len(), inputs, &d.list, d.default_index))
        .unwrap_or_default();
    let mut taken = Vec::new();
    singers
        .iter()
        .enumerate()
        .map(|(i, name)| {
            if name.is_empty() {
                return RoundInput::Waiting;
            }
            let phone = match voice(name) {
                Voice::Off => return RoundInput::Missing("Phone microphone is off"),
                Voice::Away => return RoundInput::Missing("Phone not connected"),
                Voice::On => true,
                _ => false,
            };
            if let Some(&Some((index, channel))) = assigned.get(i) {
                let device = devices.and_then(|d| d.list.iter().find(|m| m.index == index));
                if let Some(device) = device.filter(|m| m.remote == phone) {
                    let source = (device.name.clone(), channel as i64);
                    // A fallback to the first channel must not take it from
                    // the later seat that explicitly chose it.
                    let reserved = inputs.get(&(i as i64)) != Some(&source)
                        && inputs.iter().any(|(seat, input)| {
                            *input == source
                                && singers.get(*seat as usize).is_some_and(|s| !s.is_empty())
                        });
                    if !reserved && !taken.contains(&(index, channel)) {
                        taken.push((index, channel));
                        return RoundInput::Ready { source, phone };
                    }
                }
            }
            RoundInput::Missing("No microphone")
        })
        .collect()
}

impl App {
    pub(super) fn begin_leave_contest(&mut self) {
        self.open_confirmation(if self.contest.challenge().is_some() {
            AppState::ConfirmChallengeExit
        } else {
            AppState::ConfirmPartyExit
        });
    }

    pub(super) fn leave_key(&mut self, key: KeyCode) {
        // Y always pauses. Only explicit selection can finish the contest.
        if key == KeyCode::KeyR {
            return;
        }
        match self.confirm_choice(key) {
            Some(ConfirmChoice::Abort) => {
                self.resume_contest(Page::Table);
                self.pause_or_close_contest();
            }
            Some(ConfirmChoice::Restart) => self.end_early(),
            Some(ConfirmChoice::Resume) => self.resume_contest(Page::Table),
            _ => {}
        }
    }

    pub(super) fn end_early(&mut self) {
        if let Some(game) = self.contest.game.as_mut() {
            game.core_mut().end_now();
            self.keep_contest();
            self.record_contest_end();
            self.show_contest(Page::Table);
        }
    }

    pub(super) fn open_contest_mics(&mut self) {
        self.intermission.mic_origin = Some(self.game.state);
        self.start_pitch_test();
    }

    pub(super) fn contest_devices(&mut self) {
        if !matches!(
            self.game.state,
            AppState::Party
                | AppState::ChallengeSetup
                | AppState::ChallengeRound
                | AppState::ContestBreak
        ) {
            return;
        }
        self.contest.phones = self.phone_desk.connected_names();
        let devices = mic::input_devices();
        self.contest.microphones = devices.as_ref().map(|d| {
            d.list
                .iter()
                .filter(|m| !m.remote)
                .map(|m| m.max_input_channels)
                .sum::<usize>()
                + self.contest.phones.len()
        });
        self.limit_setup_singers();
    }

    pub(super) fn open_people(&mut self, place: Option<usize>) {
        let Some(game) = self.contest.game.as_ref().filter(|g| !g.finished()) else {
            return;
        };
        let page = &mut self.intermission.page;
        *page = People::default();
        if self.game.state == AppState::ChallengeTable
            || (self.game.state == AppState::Party && self.contest.page == Page::Table)
        {
            page.origin = Origin::Table;
        } else if let Some(i) = place.filter(|&i| i < game.core().people.len()) {
            page.origin = Origin::Card;
            page.show_person(game, i);
        }
        self.game.state = AppState::ContestBreak;
    }

    fn close_people(&mut self) {
        if self.intermission.page.origin == Origin::Table {
            self.resume_contest(Page::Table);
        } else {
            self.resume_contest(Page::Round);
        }
    }

    pub(super) fn intermission_key(&mut self, key: KeyCode, typed: Option<char>) {
        let Some(game) = &self.contest.game else {
            return;
        };
        let page = &mut self.intermission.page;
        if matches!(page.view, View::Name) {
            if key == KeyCode::Backspace {
                page.typed.pop();
                return;
            }
            if let Some(ch) = typed.filter(|ch| !ch.is_control()) {
                if page.typed.chars().count() < 24 {
                    page.typed.push(ch);
                }
                page.focus = Target::Accept;
                return;
            }
        }
        let controls = page.controls(game);
        match key {
            KeyCode::Escape => self.intermission_press(Target::Back),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let focus = page.focus;
                self.intermission_press(focus)
            }
            KeyCode::Tab => {
                page.focus = turn(
                    &controls,
                    page.focus,
                    if self.modifiers.shift_key() { -1 } else { 1 },
                )
            }
            _ => {
                let direction = match key {
                    KeyCode::ArrowLeft => Direction::Left,
                    KeyCode::ArrowRight => Direction::Right,
                    KeyCode::ArrowUp => Direction::Up,
                    KeyCode::ArrowDown => Direction::Down,
                    _ => return,
                };
                page.focus = step(&controls, page.focus, direction)
            }
        }
    }

    pub(super) fn selected_person(&mut self, person: Person) {
        let Some(game) = &mut self.contest.game else {
            return;
        };
        let page = &mut self.intermission.page;
        if person.name.trim().is_empty() {
            return;
        }
        if let Some(place) = page.place {
            match game.core().exchange(place, &person) {
                Ok(Exchange::Same) if page.origin == Origin::Card => self.close_people(),
                Ok(Exchange::Same) => page.show(View::People, Target::Name(place)),
                Ok(_) => page.show(View::Exchange(person), Target::Accept),
                Err(_) => page.problem = Some("This place is no longer available."),
            }
        } else {
            let result = game.join(person, page.team);
            self.people_changed(result.map(|_| ()));
        }
    }

    fn people_changed(&mut self, result: Result<(), rsing_ui::contest::Refusal>) {
        let page = &mut self.intermission.page;
        if let Err(why) = result {
            page.problem = Some(match why {
                rsing_ui::contest::Refusal::Name(_) => "This player is already in the roster.",
                _ => "This place is no longer available.",
            });
            return;
        }
        let Some(game) = &self.contest.game else {
            return;
        };
        let finished = game.finished();
        self.statistics.roster = game.core().persons();
        self.remember_people();
        self.keep_contest();
        self.tell_contest();
        if finished {
            self.record_contest_end();
            self.show_contest(Page::Table)
        } else {
            self.request_averages();
            if self.intermission.page.origin == Origin::Card {
                self.close_people();
            } else {
                let page = &mut self.intermission.page;
                let focus = match page.view {
                    View::Person(place) => Target::Name(place),
                    View::Exchange(_) => page.place.map_or(Target::Go, Target::Name),
                    _ => Target::Go,
                };
                page.show(View::People, focus);
            }
        }
    }

    pub(super) fn intermission_press(&mut self, action: Target) {
        use Target::*;
        let Some(game) = &mut self.contest.game else {
            return;
        };
        let page = &mut self.intermission.page;
        if action != Back && !page.controls(game).iter().any(|(t, _)| *t == action) {
            return;
        }
        page.problem = None;
        match action {
            Back if matches!(page.view, View::Silence(_)) => self.decide_silence(false),
            Back => {
                if !page.back() {
                    self.close_people();
                }
            }
            Go => self.close_people(),
            More(by) => {
                page.turn_page(game.core().people.len(), by);
                // The old name can be off-screen. Enter should open a player
                // on the new page instead of immediately paging back.
                if let Some((first, _)) = page.controls(game).first() {
                    page.focus = *first;
                }
            }
            Name(i) => page.show_person(game, i),
            Count(delta) => {
                if let Game::Challenge(challenge) = game {
                    let sides = challenge.active_sides().len();
                    let limit = SingerLimit::of(challenge.kind(), sides, self.contest.microphones);
                    let n = (challenge.at_once() as i32 + delta).clamp(2, limit.most as i32);
                    challenge.set_at_once(n as usize);
                    self.keep_contest();
                    self.tell_contest();
                }
            }
            Here | Pause | Out => {
                let View::Person(place) = page.view else {
                    return;
                };
                let result = match action {
                    Here => game.come_back(place),
                    Pause => game.pause(place),
                    _ => game.leave(place),
                };
                self.people_changed(result);
            }
            Replace | Join | Team(_) => {
                page.place = match page.view {
                    View::Person(i) => Some(i),
                    _ => None,
                };
                page.team = match action {
                    Team(i) => Some(i),
                    _ => None,
                };
                page.typed.clear();
                if action == Join && game.kind().limits().teams.is_some() {
                    page.show(View::Teams, Team(0))
                } else {
                    page.show(View::Name, Accept)
                }
            }
            Profiles => {
                page.focus = Profiles;
                let place = page.place.unwrap_or(game.core().people.len());
                let label = page
                    .place
                    .map(|i| game.core().name(i))
                    .unwrap_or(tr("Add player"))
                    .to_owned();
                self.choose_profile_for(ProfileTarget::Place(place), label)
            }
            Accept => {
                if let View::Exchange(person) = &page.view {
                    let result = game.replace(page.place.unwrap(), person.clone());
                    self.people_changed(result.map(|_| ()));
                } else if page.typed.trim().is_empty() {
                    self.intermission_press(Profiles);
                } else {
                    let person = Person::guest(page.typed.trim().to_owned());
                    self.selected_person(person)
                }
            }
            Repeat | CountRound => self.decide_silence(action == CountRound),
        }
    }
}

impl App {
    /// One pitched sample is enough, even a wrong note. For a medley it can
    /// be in any excerpt. A lost phone waived in the pause is already decided.
    pub(super) fn unheard(&mut self, session: &GameplaySession) -> Option<String> {
        let medley = self.medley.enabled;
        if medley {
            let end = self.medley.end_ms?;
            if session.audio.position_ms() + 1.0 < end {
                return None;
            }
        } else if session.recording.is_some()
            && !session.audio.reached_eof()
            && !session.reached_end()
        {
            return None;
        }
        let heard = &mut self.intermission.heard;
        heard.resize(session.num_players, false);
        for (any, samples) in heard.iter_mut().zip(&session.engine.samples) {
            *any |= samples.iter().any(|sample| sample.pitch.is_some());
        }
        if medley && !self.medley.remaining.is_empty() {
            return None;
        }
        let missing = |&(i, _): &(usize, &String)| {
            let failed = !medley && session.engine.uncounted[i];
            (failed || !heard[i]) && !self.intermission.waived.get(i).copied().unwrap_or(false)
        };
        let names: Vec<_> = session
            .names
            .iter()
            .enumerate()
            .take(session.num_players)
            .filter(missing)
            .map(|(_, name)| name.as_str())
            .collect();
        (!names.is_empty()).then(|| names.join(", "))
    }

    pub(super) fn ask_about_silence(&mut self, mut session: Box<GameplaySession>, names: String) {
        session.mic.stop();
        session.audio.pause();
        session.video.take();
        self.intermission.waiting = Some(session);
        self.intermission
            .page
            .show(View::Silence(names), Target::Repeat);
        self.game.state = AppState::ContestBreak;
    }

    pub(super) fn decide_silence(&mut self, count: bool) {
        let Some(session) = self.intermission.waiting.take() else {
            return;
        };
        if count {
            self.game.state = AppState::Gameplay;
            self.accept_song(session);
        } else if self.medley.enabled {
            self.leave_medley(None, false);
        } else {
            self.record_finish(&session, "aborted");
            self.finish_voice_recording(false);
            if let Some(game) = &mut self.contest.game {
                game.core_mut().begin_again();
            }
            self.show_contest(Page::Round);
        }
    }
}

#[cfg(test)]
pub(super) fn scene(name: &str, c: &mut rsing_ui::stats::Canvas<'_>) {
    let people = [
        "Ann", "Ben", "Caroline", "Dalia", "Émile", "Fatima", "Gustav", "Hannah", "Isabella",
        "Jens", "Karla", "Lino", "Mia", "Noah", "Olivia", "Pablo", "Quinn", "Rita", "Sven", "Tom",
        "Uma", "Victor", "Wanda", "Zoë",
    ];
    let mut game = Game::start(rsing_ui::contest::Start {
        kind: rsing_library::ContestKind::League,
        people: people.map(|n| Person::guest(n.to_string())).to_vec(),
        teams: (0..8).map(|t| (3 * t..3 * t + 3).collect()).collect(),
        at_once: 4,
        rounds: 24,
        medley_songs: 0,
        seed: 24,
        options: Default::default(),
    })
    .unwrap();
    game.pause(3).unwrap();
    game.leave(10).unwrap();
    let mut page = People {
        place: Some(19),
        ..Default::default()
    };
    match name {
        "people-member" => page.show(View::Person(19), Target::Replace),
        "people-exchange" => page.show(View::Exchange(Person::guest("Mia".into())), Target::Accept),
        "people-silence" => page.show(View::Silence("Tom, Dalia".into()), Target::Repeat),
        "people-teams" => page.show(View::Teams, Target::Team(3)),
        "people-join" => {
            page.typed = "Lou".into();
            page.place = None;
            page.show(View::Name, Target::Accept)
        }
        _ => {}
    }
    page.draw(&game, c);
}
