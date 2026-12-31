//! The evening of Open Mic outlives the game: it is written down a moment after every
//! change, and goes on after a restart or a crash.

use super::*;
use rsing_library::saved_contests::{Summary, SummaryState};
use rsing_library::saved_evening::{SavedEvening, SavedParty, SavedStanding, FILE};
use rsing_library::saved_states::Found;
use rsing_ui::i18n::counted;
use rsing_ui::open_mic::{OpenMic, Standing};
use rsing_ui::saved_page::{state_text, Game};

/// Changes of so short a time are written at once.
const MOMENT_MS: f64 = 1_000.0;
/// Whoever waits has waited a little longer, although nothing else has changed.
const WAITING_MS: f64 = 60_000.0;

/// So many of the standings are on the page behind the card.
const BEST: usize = 5;

/// What is known about the file.
#[derive(Default)]
pub(super) struct Kept {
    /// What the file holds in a few words; the card knows only this.
    summary: Option<Summary>,
    /// The evening was opened since the start of the game. The file is this evening.
    lives: bool,
    /// Guests and wishes of the file that wait for the songs and the network.
    pending: Option<SavedParty>,
    /// The state that was written last, and since when.
    written: Option<State>,
    since_ms: f64,
}

/// Changes with everything that the file holds, but for the time.
#[derive(Clone, Copy, PartialEq)]
struct State {
    party: u64,
    played: usize,
    rounds: Option<usize>,
    songs: usize,
}

fn standing_of(saved: &SavedStanding) -> Standing {
    Standing {
        name: saved.name.clone(),
        songs: saved.songs,
        total: saved.total,
        best: saved.best,
        best_song: saved.best_song.clone(),
    }
}

impl App {
    /// The statistics are open, and so is the folder of the evening.
    pub(super) fn find_evening(&mut self) {
        let found = self.saved_states.keeper.load::<SavedEvening>(FILE);
        self.open_mic.kept.summary = SavedEvening::summary_of(&found);
        // Before this, nothing could be written.
        self.open_mic.kept.written = None;
        match found {
            // Somebody was faster than the disk and has opened the page already.
            Found::State(evening) if self.open_mic.kept.lives => {
                if self.open_mic.page.played == 0 {
                    self.take_over(evening);
                }
            }
            Found::Broken(problem) => eprintln!("[rsing] {FILE}: {problem}"),
            _ => {}
        }
        self.refresh_cards();
    }

    pub(super) fn evening_summary(&self) -> Option<&Summary> {
        self.open_mic.kept.summary.as_ref()
    }

    /// What the page behind the card shows. Nothing while the evening runs: then the card
    /// leads straight back.
    pub(super) fn saved_evening(&self) -> Option<Game> {
        let kept = &self.open_mic.kept;
        let summary = kept.summary.as_ref().filter(|_| !kept.lives)?;
        let usable = matches!(summary.state, SummaryState::Songs(_));
        let (mut lost, mut rows) = (Vec::new(), Vec::new());
        if let Found::State(evening) = self.saved_states.keeper.load::<SavedEvening>(FILE) {
            let table = OpenMic {
                standings: evening.standings.iter().map(standing_of).collect(),
                ..OpenMic::default()
            };
            let best = table.standings.iter().take(BEST).enumerate();
            rows.extend(best.map(|(at, standing)| {
                let who = format!("{}. {}", table.place(at), standing.name);
                [who, standing.average().to_string()]
            }));
            let wishes = evening.party.wishes.len();
            if wishes > 0 {
                let wishes = counted("1 wish", "{n} wishes", wishes);
                rows.push([tr("Queue").to_string(), wishes.clone()]);
                lost.push(wishes);
            }
            let guests = evening.standings.len();
            if guests > 0 {
                let (one, many) = ("The standings of 1 guest", "The standings of {n} guests");
                lost.push(counted(one, many, guests));
            }
        }
        Some(Game {
            state: Some(state_text(summary.state)),
            date: match usable {
                true => rsing_platform::config::format_local_date(summary.saved_at),
                false => String::new(),
            },
            people: summary.people.clone(),
            rows,
            usable,
            new: "New evening",
            lost,
            ..Game::default()
        })
    }

    pub(super) fn continue_evening(&mut self) {
        if let Found::State(evening) = self.saved_states.keeper.load(FILE) {
            self.take_over(evening);
        }
        self.open_open_mic();
    }

    /// The old evening goes at once: somebody was asked.
    pub(super) fn new_evening(&mut self) {
        self.saved_states.keeper.delete::<SavedEvening>(FILE);
        self.open_mic.kept.summary = None;
        self.open_open_mic();
    }

    fn take_over(&mut self, evening: SavedEvening) {
        let page = &mut self.open_mic.page;
        (page.rounds, page.played) = (evening.rounds, evening.played);
        page.standings = evening.standings.iter().map(standing_of).collect();
        self.open_mic.kept.pending = Some(evening.party);
        if self.open_mic.page.running {
            self.offer_songs();
        }
    }

    /// The page is open now, whichever way it was opened.
    pub(super) fn evening_lives(&mut self) {
        self.open_mic.kept.lives = true;
    }

    /// The songs and the page of the phones are there: guests and wishes come back.
    pub(super) fn resume_party(&mut self) {
        let Some(room) = self.phone_desk.room() else {
            return;
        };
        let Some(party) = self.open_mic.kept.pending.take() else {
            return;
        };
        let library = &self.game.library;
        let songs = rsing_library::playlists::SongFinder::new(library);
        let key = |index: usize| library[index].facts.key.clone();
        room.resume(&party, |song| songs.find(song).map(key));
    }

    /// Once per frame.
    pub(super) fn keep_evening(&mut self, dt_ms: f64) {
        let kept = &mut self.open_mic.kept;
        kept.since_ms += dt_ms;
        if !kept.lives || kept.since_ms < MOMENT_MS {
            return;
        }
        let room = self.phone_desk.room();
        let state = State {
            party: room.map_or(0, |room| room.revision()),
            played: self.open_mic.page.played,
            rounds: self.open_mic.page.rounds,
            songs: self.open_mic.page.standings.len(),
        };
        let late = self.open_mic.kept.since_ms >= WAITING_MS;
        let waits = room.is_some_and(|room| !room.queue().is_empty());
        if self.open_mic.kept.written != Some(state) || (late && waits) {
            self.open_mic.kept.written = Some(state);
            self.write_evening();
        }
    }

    /// Also the last step before the end of the game.
    pub(super) fn write_evening(&mut self) -> bool {
        let page = &self.open_mic.page;
        let kept = &mut self.open_mic.kept;
        if !kept.lives {
            return true;
        }
        kept.since_ms = 0.0;
        let standing = |standing: &Standing| SavedStanding {
            name: standing.name.clone(),
            songs: standing.songs,
            total: standing.total,
            best: standing.best,
            best_song: standing.best_song.clone(),
        };
        // Without a network, the guests of the file are still waiting.
        let party = kept.pending.clone();
        let party = party.or_else(|| Some(self.phone_desk.room()?.party()));
        let evening = SavedEvening {
            saved_at: rsing_library::stats::now(),
            rounds: page.rounds,
            played: page.played,
            standings: page.standings.iter().map(standing).collect(),
            party: party.unwrap_or_default(),
        };
        if !evening.is_empty() {
            if !self.saved_states.keeper.owns_files() {
                // This copy of the game has no file. The Open Mic card can
                // still reopen the live queue and standings in this session.
                kept.summary = Some(evening.summary());
                return false;
            }
            if !self.saved_states.keeper.save(FILE, &evening) {
                return false;
            }
            kept.summary = Some(evening.summary());
        } else if kept.summary.take().is_some() {
            self.saved_states.keeper.delete::<SavedEvening>(FILE);
        }
        true
    }
}

#[cfg(test)]
#[path = "kept_evening_tests.rs"]
mod tests;
