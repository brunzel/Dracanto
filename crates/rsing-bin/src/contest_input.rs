//! Input shared by the five round pages. Moving a focus never pays for a song.
use super::*;
use rsing_ui::challenge::RoundFocus as Field;
use rsing_ui::contest_screen::{payers, Focus};
use rsing_ui::navigation::Direction;
use rsing_ui::party_screen::{step, turn};

impl Contest {
    /// Keep locked singers in their visible positions, but skip them when
    /// moving the selection. A pointer on a lock still needs a starting point.
    pub(super) fn navigation_targets(
        &self,
        game: &contest::Game,
        table: bool,
    ) -> Vec<(Focus, rsing_render::Rect)> {
        let mut targets = self.controls.targets(game, table, self.microphones);
        if let Some((Focus::Choose(place), _)) = targets.first() {
            if let Some(side) = game.core().side_of(*place) {
                let singers = game.core().candidates(side);
                targets.retain(|(target, _)| {
                    *target == self.controls.focus
                        || singers
                            .iter()
                            .any(|s| *target == Focus::Choose(s.place) && s.may_sing())
                });
            }
        }
        targets
    }
}

impl App {
    pub(crate) fn update_neighbors(&mut self) {
        if !(self.game.state == AppState::ChallengeRound
            || (self.game.state == AppState::Party && self.contest.page == Page::Round))
        {
            return;
        }
        let Some(game) = &self.contest.game else {
            return;
        };
        let core = game.core();
        if self
            .contest
            .neighbor_key
            .as_ref()
            .is_some_and(|(id, revision)| *id == core.id && *revision == core.revision())
        {
            return;
        }
        let controls = &mut self.contest.controls;
        controls.neighbors = core.neighbors(&self.game.library);
        // A medley has no neighbor cards, but may still have another full draw.
        controls.no_alternative = core.ready()
            && controls.neighbors().iter().all(Option::is_none)
            && !core.can_redraw(&self.game.library);
        self.contest.neighbor_key = Some((core.id.clone(), core.revision()));
    }

    fn at_table(&self) -> bool {
        self.game.state == AppState::ChallengeTable
            || (self.game.state == AppState::Party && self.contest.page == Page::Table)
    }

    pub(crate) fn round_key(&mut self, key: KeyCode) {
        use KeyCode::*;
        let table = self.at_table();
        let Some(game) = self.contest.game.as_ref() else {
            return;
        };
        if table
            && matches!(
                game,
                contest::Game::TicTacToe(_)
                    | contest::Game::Tournament(_)
                    | contest::Game::Groups(_)
            )
        {
            return self.board_key(key);
        }
        let controls = &self.contest.controls;
        let targets = self.contest.navigation_targets(game, table);
        let focus = controls.selected(game, &targets);
        // A singer or joker dialog replaces the round's buttons and shortcuts.
        let shown = |target| targets.iter().any(|(item, _)| *item == target);
        let round_open = !table && shown(Focus::Start);
        let next = match key {
            KeyM if shown(Focus::Microphones) => return self.open_contest_mics(),
            KeyT if shown(Focus::Table) => return self.open_standings(focus),
            Escape if table && (controls.from_round || game.finished()) => {
                return self.contest_press(Focus::Start);
            }
            Escape if table => return self.pause_or_close_contest(),
            Escape if controls.payment.is_some() => {
                let song = self.contest.controls.payment.take().flatten();
                return self.set_round_focus(song.map_or(Focus::Joker, Focus::Neighbor));
            }
            Escape => {
                let game = self.contest.game.as_mut().unwrap();
                let core = game.core();
                let previous = core.chooser().and_then(|_| {
                    let seat = core.previous_choice()?;
                    core.current()?.seats[seat].singer
                });
                if let Some(place) = previous {
                    game.core_mut().choose_again();
                    self.keep_contest();
                    self.set_round_focus(Focus::Choose(place));
                } else if matches!(
                    game,
                    contest::Game::TicTacToe(_)
                        | contest::Game::Tournament(_)
                        | contest::Game::Groups(_)
                ) {
                    // This is the parent page, not a detour from the round.
                    self.show_contest(Page::Table);
                } else {
                    self.pause_or_close_contest();
                }
                return;
            }
            Enter | NumpadEnter => return self.contest_press(focus),
            KeyR | KeyJ if round_open => {
                if game.core().ready() {
                    return self.offer_payment(None);
                }
                return self.draw_contest_song(None);
            }
            Digit1 | Digit2 | Digit3 | Digit4 | Digit5 | Digit6 | Numpad1 | Numpad2 | Numpad3
            | Numpad4 | Numpad5 | Numpad6
                if round_open && !game.core().is_challenge() =>
            {
                let seat = match key {
                    Digit1 | Numpad1 => 0,
                    Digit2 | Numpad2 => 1,
                    Digit3 | Numpad3 => 2,
                    Digit4 | Numpad4 => 3,
                    Digit5 | Numpad5 => 4,
                    _ => 5,
                };
                if let Some(side) = game
                    .core()
                    .current()
                    .and_then(|r| r.seats.get(seat))
                    .map(|seat| seat.side)
                {
                    self.draw_contest_song(Some(side));
                }
                return;
            }
            Tab => turn(
                &targets,
                focus,
                if self.modifiers.shift_key() { -1 } else { 1 },
            ),
            // Inside the filter, Left/Right change a value and Down advances
            // to the next field. Elsewhere follow the visible button positions.
            ArrowUp if focus == Focus::Shelf => Focus::Kind,
            ArrowUp if focus == Focus::Start && shown(Focus::Kind) => Focus::Kind,
            ArrowDown if focus == Focus::Kind && shown(Focus::Shelf) => Focus::Shelf,
            ArrowDown if matches!(focus, Focus::Kind | Focus::Shelf) => Focus::Start,
            ArrowLeft | ArrowRight if matches!(focus, Focus::Kind | Focus::Shelf) => {
                let field = if focus == Focus::Kind {
                    Field::Kind
                } else {
                    Field::Value
                };
                if let Some(c) = self.contest.challenge_mut() {
                    c.change_choice(field, if key == ArrowLeft { -1 } else { 1 });
                    self.keep_contest();
                }
                return;
            }
            ArrowUp | ArrowDown | ArrowLeft | ArrowRight => {
                let dir = match key {
                    ArrowUp => Direction::Up,
                    ArrowDown => Direction::Down,
                    ArrowLeft => Direction::Left,
                    _ => Direction::Right,
                };
                step(&targets, focus, dir)
            }
            _ => return,
        };
        self.set_round_focus(next);
    }

    pub(crate) fn set_round_focus(&mut self, focus: Focus) {
        self.contest.controls.focus = focus;
        if matches!(focus, Focus::Kind | Focus::Shelf) {
            self.contest.controls.filter_confirmed = false;
        }
        if let Some(c) = self.contest.challenge_mut() {
            c.focus = match focus {
                Focus::Kind => Field::Kind,
                Focus::Shelf => Field::Value,
                Focus::Table => Field::Table,
                Focus::Joker => Field::Joker,
                _ => Field::Primary,
            };
        }
    }

    fn open_standings(&mut self, focus: Focus) {
        let confirmed = self.contest.controls.filter_confirmed;
        self.show_contest(Page::Table);
        // The shortcut resumes the selected control. The standings button
        // returns to the round's main action so Enter won't reopen the table.
        self.contest.round_opener = match focus {
            Focus::Table => confirmed.then_some((Focus::Start, true)),
            _ => Some((focus, confirmed)),
        };
        self.contest.controls.from_round = true;
        self.contest.board_focus.from_round = true;
    }

    pub(super) fn contest_press(&mut self, focus: Focus) {
        let Some(game) = self.contest.game.as_ref() else {
            return;
        };
        let table = self.at_table();
        let targets = self
            .contest
            .controls
            .targets(game, table, self.contest.microphones);
        if !targets.iter().any(|(target, _)| *target == focus) {
            return;
        }
        // A click can open a dialog without a keyboard or hover event first.
        // Keep its opener selected when the dialog is dismissed.
        if matches!(
            focus,
            Focus::Person(_) | Focus::People | Focus::Leave | Focus::Microphones
        ) {
            self.contest.controls.focus = focus;
        }
        match focus {
            Focus::Table => self.open_standings(focus),
            Focus::Leave => self.begin_leave_contest(),
            Focus::People => self.open_people(None),
            Focus::Person(place) => self.open_people(Some(place)),
            Focus::Microphones => self.open_contest_mics(),
            Focus::Fewer(count) => {
                if let Some(c) = self.contest.challenge_mut() {
                    c.set_at_once(count);
                    self.keep_contest();
                    self.tell_contest();
                }
                self.contest.controls.reset();
            }
            Focus::Start if table && game.finished() => {
                let shown = if game.core().is_challenge() {
                    self.ui_motion.shown_ms(self.game.state)
                } else {
                    game.core().presentation_ms
                };
                if shown >= FINALE_MS {
                    self.leave_contest();
                }
            }
            Focus::Start if table => {
                self.contest.notice = None;
                self.show_contest(Page::Round);
            }
            Focus::Start if !game.core().waits_for().is_empty() => self.open_people(None),
            Focus::Start | Focus::Kind | Focus::Shelf if self.contest.controls.filtering(game) => {
                self.contest.controls.filter_confirmed = true;
                self.set_round_focus(Focus::Start);
            }
            Focus::Start if game.core().ready() => self.start_contest_round(),
            Focus::Start => self.draw_contest_song(None),
            Focus::Choose(place) => {
                if let Some(game) = &mut self.contest.game {
                    if game.core_mut().choose(place) {
                        self.keep_contest();
                        self.contest.controls.reset();
                    }
                }
            }
            Focus::Neighbor(song) => self.offer_payment(Some(song)),
            Focus::Joker => self.offer_payment(None),
            Focus::Pay(side) => {
                if let Some(song) = self.contest.controls.payment.take() {
                    self.buy_song(song, Some(side));
                }
            }
            // The filter was already accepted. Clicking it reopens the field.
            Focus::Kind | Focus::Shelf => self.set_round_focus(focus),
        }
    }

    fn offer_payment(&mut self, song: Option<usize>) {
        let Some(game) = &self.contest.game else {
            return;
        };
        let eligible = payers(game.core());
        if self.contest.controls.no_alternative {
            self.contest.notice = (!eligible.is_empty()).then_some(NO_OTHER_SONG);
            return;
        }
        if game.core().is_challenge() {
            return self.buy_song(song, None);
        }
        match eligible.as_slice() {
            [] => {}
            [only] => self.buy_song(song, Some(*only)),
            _ => self.contest.controls.payment = Some(song),
        }
    }

    fn buy_song(&mut self, song: Option<usize>, payer: Option<usize>) {
        self.contest.controls.reset();
        if let Some(song) = song {
            if let Some(game) = &mut self.contest.game {
                let taken = game
                    .core_mut()
                    .take_neighbor(&self.game.library, song, payer);
                self.contest.notice = (!taken).then_some(NO_OTHER_SONG);
                self.keep_contest();
                self.update_neighbors();
            }
        } else {
            self.draw_contest_song(payer);
        }
    }
}
